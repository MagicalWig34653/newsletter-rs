# Decisions

Short entries: date, decision, reason. Append new entries at the bottom.

## 2026-12-04 – First send: photos only as a link

Decision (Lino, 07:11): For the first send, photos as an `https://` link in the HTML are enough; photos from the
chat come in stage 2.
Reason: The first send (Mon 7.12.) was not to depend on a new storage.

## 2026-12-04 – Stage 2: photos from the chat via the attachment's download link

Decision: New tool `foto_uebernehmen` (permission `assistent.versenden`). The assistant passes on the
download link of the photo from the chat (e.g. the short-lived link of a chat attachment) and a short
description as alternative text. The program downloads the photo itself and returns a finished `<img>` for
`entwurf_speichern`.
Reason: An assistant cannot reliably pass the bytes of a chat image as a tool argument
(a phone photo would be millions of characters of Base64); chat platforms do provide a download link for attachments.

## 2026-12-04 – Stage 2: sources, storage, size, deletion period

- **Only registered sources:** `NEWSLETTER_FOTO_QUELLEN` (origins, separated by commas); without an entry
  the transfer is off. No redirects, 20 s timeout, at most 15 MB. Reason: otherwise the program would
  fetch arbitrary addresses (including internal services in the server network).
- **Storage in the database** (table `fotos`), public under `/fotos/<zufall>.jpg`. Reason: no
  additional volume in operation, the photos are included in the database backup; a
  photo is usually 100–300 KB after downscaling.
- **Size/format:** Exif rotation applied, downscaled to 1200 pixels wide (600 pixels in the mail,
  doubled for sharp screens), re-saved as JPEG (quality 82). JPEG, PNG and
  WebP are accepted; HEIC is not (the message says what to do). Reason: mail programs show JPEG everywhere; the
  re-saving removes Exif data such as location and device.
- **Deletion period:** The program deletes photos that appear in no newsletter after 7 days (with every
  new photo and hourly). Photos in newsletters stay as long as the newsletter exists. Reason: mail programs
  load images on opening, even weeks after sending.
- **Alternative text is mandatory** (`beschreibung`, at most 300 characters). Reason: accessibility and
  display when a mail program blocks images.

## 2026-12-04 – Sign-in only by passkey (card 37B8D811)

- **Passkey only** (WebAuthn) for the administration and the assistant's OAuth sign-in (`/mcp`); password sign-in,
  `/verwaltung/passwort` and Argon2 are removed. Reason: the assignment; same build as Todolino, thermoctl and
  form-backend. Without a password there is nothing that can be guessed, reused or phished.
- **First administrator** via `newsletter benutzer anlegen`, which prints a one-time setup link (60 minutes);
  further people by invitation (48 hours). Reason: no default access; invitees often do not open the
  invitation right away.
- **Several passkeys** per account, the last one cannot be removed (`409`). Reason: otherwise you lock yourself out
  with one click.
- **New passkey** via a link by mail (one-time): requested yourself via „Kein Passkey zur Hand?“
  (60 minutes, answer always the same) or sent by an administrator (48 hours like an invitation);
  redeeming it ends all sessions.
  Reason: replaces the password reset with the same security (access to the mailbox); without it a
  lost phone of the only administrator would require work on the server.
- **Verification in the program** (ES256 with `p256`, CBOR with `ciborium`) instead of `webauthn-rs`. Reason: `webauthn-rs`
  needs OpenSSL and breaks the multi-arch build; the scope (ES256 only, without attestation) is small and
  fully tested.
- **Rules:** discoverable keys and user verification mandatory, no attestation; challenge 5 minutes,
  once, bound to purpose and person or link; a counter that goes backwards is rejected; externally the same
  answer for every error, the reason is only in the log. Reason: usual minimum requirements; the same
  answer does not reveal whether an address or a key exists.
- **Passkey in autofill (21.12.2026):** The sign-in page additionally offers the passkey in the e-mail field
  (Conditional UI); the button stays. The offer fetches its challenge with its own rate limit
  (`passkey/optionen?autofill=true`) and renews it shortly before expiry. Reason: it runs on every page view and
  must not use up the button's attempts.
- **Domain and origin** come from `NEWSLETTER_PUBLIC_URL` (overridable with `NEWSLETTER_PASSKEY_RP_ID` and
  `NEWSLETTER_PASSKEY_ORIGIN`). Without `https://` and a name (except `localhost`) passkeys are off, the program
  warns at startup. Reason: browsers only allow passkeys this way; tests therefore run under `http://localhost`.

## 2026-12-04 Operation in Swarm like Todolino/Timetrack

- **Decision:** Swarm stack `deploy/swarm/stack.yaml` with `deploy/swarm/update.sh` (dry run, backup,
  migration job, rolling, rollback path) and image `ghcr.io/magicalwig34653/newsletter-rs` (linux/amd64 + linux/arm64,
  tags `sha-<kurz>` and `latest` on every push to `main`, semver on releases `v1.2.3`).
- **Reason:** Lino 4.12. ~18:10 “Make it run like Timetrack or Todolino” („Mach dass es so läuft wie Timetrack oder Todolino“); this also means the new
  GHCR package `newsletter-rs` is wanted. Structure after the template `vorlagen/server-projekt` of the rulebook.

## 2026-12-04 One `.env` in the root folder for Swarm and Compose

- **Decision:** `.env.example` lives in the root folder and replaces `deploy/beispiel.env`. Compose moves to
  `deploy/compose/compose.yaml` and reads the same `.env`; it keeps its own MariaDB and Mailpit for a host
  without Swarm and keeps the passwords in `.env` (rule COMPOSE is “may”).
- **Reason:** rules ENV-WURZEL/ENV-ORT; no second env file next to the new one. Compose stays as a second way (F4).

## 2026-12-04 Secrets as `DATABASE_URL_FILE` and `SMTP_PASS_FILE`

- **Decision:** The program reads `DATABASE_URL` and `SMTP_PASS` optionally from a file (`*_FILE`); both
  at the same time is an error. In Swarm these are the secrets `<STACK>_database_url` and `<STACK>_smtp_pass`.
- **Reason:** rule SECRETS. The whole database URL as one secret instead of host/user/password individually: smallest
  change to the program, host and TLS options (`?ssl-mode=required`) are included in the secret.

## 2026-12-04 Migration as a one-off job, `/health` and `/ready`

- **Decision:** `newsletter migrate` applies the migrations under the existing lock
  `GET_LOCK('migration:<db>')`; in Swarm the replicas do not migrate themselves (`NEWSLETTER_MIGRATE_ON_START=aus`).
  `/health` checks only the process, `/ready` database and schema (all migrations of this image applied, newer ones
  do not matter). `/healthz` stays as an alias of `/ready`; `newsletter healthcheck` checks `/ready`. Without Swarm
  (Compose, tests) applying at startup stays the default.
- **Reason:** rules MIGRATION-JOB and HEALTH. Because `/ready` tolerates newer migrations, on rollback the
  previous image starts against the newer schema (expand/contract); before, `sqlx` then aborted the start.

## 2026-12-04 One replica

- **Decision:** `NEWSLETTER_REPLICAS=1` as default, `order: start-first` on update.
- **Reason:** The sign-up throttling counts in process memory (concept, section 6); several replicas
  would each have their own counters. Sending is protected against double runs by `GET_LOCK('versand:<db>')` and
  `SKIP LOCKED`, so the short overlap of two instances during an update is harmless.

## 2026-12-04 Decisions in this file instead of `docs/adr/`

- **Decision:** ADRs are here in `docs/entscheidungen.md`.
- **Reason:** The orchestrator's maintenance cycle (Lino 4.12.) requires this file; the rule ADR is “should”.

## 2026-12-03 – Reader IP only via registered proxies

Decision: `X-Forwarded-For` only counts when the connection comes from an address in
`NEWSLETTER_TRUSTED_PROXIES` (CIDR, IPv4/IPv6), and is read from the right (`src/proxy.rs`). The old
switch variable `NEWSLETTER_TRUST_PROXY` aborts startup.
Reason: A simple switch would have allowed any sender to fake a foreign IP in throttling and
proof of consent.

## 2026-12-04 – Sign-up forwarded via the website server: the same way (card 3B2615AD)

Decision: If the website's server forwards the sign-up, it is entered with its fixed address in
`NEWSLETTER_TRUSTED_PROXIES` and sets `X-Forwarded-For`. No second mechanism (such as a
shared secret or signed header). Without a fixed, own address of the website server, the link to
`/anmelden` applies.
Reason: The proxy list already solves the problem in a forgery-proof way (a value only counts from registered
senders); a second way would be double maintenance. Evidence: E2E test
`n2_weitergereichte_anmeldung_ueber_den_website_server`.

## 2026-12-04 – Mailchimp import takes the export ZIP directly (card 8511A5E2)

- **ZIP in the same import solution** (`import::zip_lesen`, used by `import mailchimp --zip` and the page
  *Import*), the kind follows from the file name. Reason: the export comes as a ZIP; unpacking and assigning by hand
  is a source of errors.
- **Small own ZIP reader with `flate2`** (was already in the dependency tree) instead of the crate `zip`. Reason:
  `zip` brings several new crates with it; only the table of contents, Deflate and checksum are needed.
  **Replaced on 20.12.2026** (below: “ZIP only with the crate `zip`”).
- **An unknown CSV in the ZIP aborts**, `nonsubscribed_…` and SMS are named but not taken over.
  Reason: nothing is missing unnoticed, and nobody is written to without having signed up.
- **`UNSUB_TIME`/`CLEAN_TIME` in the subscribers' field is rejected.** Reason: otherwise unsubscribed people would be
  written to again.
- **The assistant (`import_mailchimp`) stays with individual CSV files.** Reason: for the first send
  administration and subcommand are enough.

## 2026-12-05 Image only via CI, values with spaces quoted in `.env`

- **Decision:** The image for GHCR still comes only from `.github/workflows/image.yml` (built natively per
  platform, smoke, Swarm smoke, then push by digest; tags `sha-<kurz>` and `latest`). No second push from the Mac,
  even if an assignment names `:<kurz>` without a prefix.
- **Reason:** This way has been decided since 4.12. (entry “Operation in Swarm”, Lino's answer to F1); `update.sh`
  and the deploy instructions expect `sha-<kurz>`. A second way would have differing tags and images without smoke.
- **Decision:** Values with spaces are in quotation marks in `.env.example`; a test reads the
  template with Bash like `update.sh`.
- **Reason:** The sign-up text without quotation marks made the Swarm smoke fail (image run 47488431213) and
  would have aborted `update.sh` on the server as well.

## 2026-12-05 First installation and settings via `setup.sh` and `settings.sh`

- **Decision:** `deploy/swarm/setup.sh` creates on first installation `.env` (mode 0600, from `.env.example`)
  and the secrets `<STACK>_database_url` and `<STACK>_smtp_pass` and then calls `update.sh` (first
  `--dry-run`). `deploy/swarm/settings.sh` changes values by menu or `--set`, checked against
  `deploy/swarm/config-registry.tsv`. Rollout happens only via `update.sh`, newly for this `update.sh --redeploy`
  (same version, new values, without migration). Both write values with spaces in quotation marks and
  never silently overwrite an existing `.env` or a secret. Model: Formular-Backend, without its
  server key, start password, tenants, Compose special cases and registry queries.
- **Reason:** Lino in the review: setup.sh and settings.sh were missing in the deploy branch. The manual way (`cp .env.example`,
  `sed`, `docker secret create`) was error-prone (unquoted values made `update.sh` fail), and after
  a change to `.env` there was only a manual `docker stack deploy`. One table for check and menu keeps
  both scripts the same; `scripts/test-deploy-skripte.sh` (in `make test` and CI) and the Swarm smoke check them.

## 2026-12-05 – Website connection via a PHP library with key and Turnstile (card 3B2615AD)

- **Decision (Lino, review BBE6748F):** The website's server forwards sign-ups with a small
  PHP library (`sdk/php`, after the pattern of the Formular-Backend SDK) to `POST /api/website/anmelden`.
  It identifies itself with a shared key (HMAC-SHA256 over time and content, ±5 minutes) and sends
  the reader IP and the Turnstile response along. For the website this replaces the entry of 4.12. (website server in
  `NEWSLETTER_TRUSTED_PROXIES`); the proxy way for `/api/anmelden` remains for other uses.
- **Reason:** The key does not depend on a fixed outgoing address of the website server (shared
  hosting); Turnstile protects the form against programs before a confirmation mail goes out.
- **Decision:** Turnstile (Cloudflare), no alternative. The program checks the response itself (with the
  reader IP) and rejects if Turnstile is unreachable (`503`, nothing saved).
- **Reason:** The website's forms already use Turnstile via the Formular-Backend; widget and key pair
  therefore exist, the reader sees the same check. Letting through without a check would mean that an outage
  switches the protection off.
- **Decision:** In Swarm, key and Turnstile secret are always secrets (`<STACK>_website_key`,
  `<STACK>_turnstile_secret`); an empty file switches the website connection off. Without both together or with
  a key shorter than 32 characters the program does not start.

## 2026-12-05 – No external network `proxy`: host port like Todolino (review D60DF04D on card E2CEA4FC)

- **Decision:** The stack no longer depends on any foreign network. It brings its overlay network `intern` and
  publishes the app via the routing mesh on `NEWSLETTER_SWARM_PORT` (default 38090; Todolino 38080). The
  server's TLS proxy forwards to `127.0.0.1:38090`. `setup.sh` asks for the port and needs no Docker network.
  Replaces the entry below (setup.sh creates `proxy`), still before any deploy.
- **Reason:** Lino: “Why the network at all? How does e.g. Todolino solve it?” („Wozu überhaupt das Netz? Wie löst es z.b. Todolino?“) Todolino and the Formular-Backend manage
  without a foreign network; the network `proxy` was only meant for a Traefik in Swarm, which is not needed on the server.
  A host port is the same setup as for the other services.
- **Consequence:** Via the routing mesh the proxy arrives from the network `ingress`; this network belongs in
  `NEWSLETTER_TRUSTED_PROXIES`. The port is open on all interfaces (Swarm cannot bind to 127.0.0.1)
  and must be blocked from outside (`DOCKER-USER`), otherwise the reader IP could be faked by a direct call.
  The Swarm smoke checks the stored reader IP via this way.

## 2026-12-05 – `setup.sh` creates the missing overlay network `proxy` (review on card E2CEA4FC)

- **Decision:** If the network `proxy` is missing, `setup.sh` creates it together with the secrets
  (`docker network create --driver overlay --attachable proxy`); the dry run shows this, afterwards it names the
  connection of the central proxy (`docker service update --network-add proxy …`). If `proxy` exists, but not as
  `overlay/swarm`, `setup.sh` aborts before anything is created.
- **Reason:** On the first attempt `setup.sh` aborted with „Overlay-Netz proxy fehlt“ without helping further. The
  Formular-Backend likewise creates its network itself. A foreign network of the same name is never removed or
  rebuilt, because other services may depend on it.

## 2026-12-05 Fewer CI runs (card 5974F6C5)

- **Decision:** `ci.yml` runs on `push` only on `main`, branches via their pull request; a new run
  for the same PR or branch cancels the older one (`concurrency`, `cancel-in-progress`). Draft PRs get
  only `test` and `gitleaks`, `e2e` starts with “Ready for review”. By hand every workflow goes via
  `workflow_dispatch`.
- **Decision:** The multi-arch build (`image.yml`) runs only for `main` and release tags, no longer for
  branches and PRs; on `main` no running build is cancelled, so that every state gets its `sha-<kurz>`
  (entry “Operation in Swarm”). `deploy-branch.yml` cancels an older run, the new one transfers the whole
  state. There were no schedules (`schedule`).
- **Reason:** Every push to a branch with a PR started CI and Image twice (push and pull_request), per
  iteration about 2 × 6 minutes of multi-arch build on two runners. A broken Dockerfile now only shows on
  `main`; the smoke before the push prevents a bad image in GHCR there.

## 2026-12-05 – Tenants, mail servers and senders in administration (card C1C8F813, concept `docs/konzept/mandanten.md`)

- **Decision:** Outbox, sender and send limits are no longer in the environment, but as
  mail servers in the database (table `mailserver`); several per tenant, exactly one is the default. Every newsletter
  chooses its mail server (preset: default); confirmation, welcome, unsubscribe and response mails go via
  the default. Everything belongs to a tenant (`mandanten`, `mandant_id` in contacts, newsletters, groups, photos,
  log); stage 1 works only with tenant 1, stage 2 (own sub-card) brings several tenants.
- **Reason:** Lino: “All of that should be configurable per mail server. There should not be only one mail server.
  In theory the system should be able to manage many customers, mail servers, newsletters etc.” („Das soll man alles je Mailserver einstellen können. Es soll nicht nur einen Mailserver geben.
  Theoretisch soll das System viele Kunden, Mailserver, Newsletter usw. verwalten können.“) Having the column `mandant_id`
  now already (with default 1) saves a second conversion of all tables later.
- **Decision:** New permission `mailserver.verwalten` (group „Verwaltung“ gets it by migration). The selection in the
  newsletter only needs `versand.bearbeiten` and shows only label and sender, no credentials.
- **Decision:** The password is only in the database encrypted (AES-256-GCM, `v1:<Kennung>:<Nonce>:…`,
  key `NEWSLETTER_ENCRYPTION_KEY`, in Swarm as secret `<STACK>_encryption_key`) and never goes to the
  user interface; left empty, it stays unchanged on editing. Without a valid key the program does not
  start. If the key does not match (different identifier), the administration shows „Passwort neu eingeben“ instead of failing
  silently. `setup.sh` generates the key, `update.sh` creates it on existing installations, never replaces it.
- **Decision:** One-time takeover on first start: from `SMTP_*`, `NEWSLETTER_SENDER_NAME` and
  `NEWSLETTER_SEND_PER_*` the default mail server is created, under a row lock and with a timestamp on the tenant.
  Later starts change nothing, even with other values (only a note in the log). The old variables remain
  as an empty group „Einmalige Übernahme“ in `.env.example` and the registry, so that old `.env` files stay valid.
- **Reason:** The send on Mon 7.12. must not depend on a new setup; an update without manual work must
  keep sending. A takeover on every start would silently overwrite changes made in the administration.
- **Decision:** The Swarm stack no longer mounts `<STACK>_smtp_pass`; after the update the password is entered
  once in the administration (the card shows „Passwort fehlt“). A rollback across this version
  needs the old checkout of `deploy`; only delete `smtp_pass` when the test mail has arrived via the new way.
- **Decision:** The mail server belongs to the checked state of a newsletter (fingerprint of the test mail): whoever
  changes it must send a new test mail. It can only be chosen in the draft. Deleting is not possible for the default
  and not as long as an unfinished newsletter uses it; finished newsletters keep their report.
- **Decision:** Throttling per mail server: the limits count the sends of all newsletters of the same
  mail server; two mail servers do not slow each other down.

## 2026-12-06 – Deploy scripts at Formular-Backend level (card 1EC18CA9)

- **Decision:** All operating scripts (Swarm and Compose) load `deploy/swarm/lib.sh`: colours, messages,
  terminal interface (whiptail/dialog, otherwise line mode, without a terminal only options), shared update helpers. The
  Compose scripts are thin wrappers or own scripts on the same library; existing paths, options and
  `stack.yaml` stay unchanged (only additions).
- **Reason:** Before, there were three copies of the same helpers and for Compose only one file. One library keeps handling
  and checks the same (221+ script tests, `shellcheck -x`).

## 2026-12-06 – `setup.sh` only asks server things; the sender belongs in administration

- **Decision:** `setup.sh` asks for no sender name. The own way for this from this branch (setting
  „Absendername“, table `settings`) was dropped again before the merge: since 7.12. outbox and
  sender are mail servers in administration (entry of 5.12.), there is no second solution for it.
- **Reason:** Lino on 6.12.: “Also still asks for the sender” („Fragt auch noch nach Absender“) – that is not a server question.

## 2026-12-06 – Compose: passwords in `.env`, backup and restore with own scripts

- **Decision:** Under Compose, `setup.sh` generates the database passwords and writes them into `.env` (0600,
  never in output); `settings.sh` does not report secrets there as an error. `backup.sh` backs up via `mariadb-dump`
  in the container (the password stays there), `restore.sh` requires a confirmation. `/health` and `/ready` name the version.
- **Reason:** Compose has no Docker secrets; the alternative would be a second secret system. The version in the
  response makes `healthcheck.sh` and the check after an update unambiguous.

## 2026-12-06 – Rework after acceptance: pictures from a real Swarm, no merge before the send

- **Decision:** The pictures of the Swarm way are made in a real throwaway Swarm (`scripts/bilder-swarm.sh`),
  no longer with a Docker dummy. The list of changes is in the confirmation dialog itself (scrollable), only what is new since the
  running version. k6/deploy-niveau is merged to `main` only after Lino's review and after the send of 7.12.
- **Reason:** Acceptance f-8eada36c (findings 1–3, 9): a decision without visible changes and a Swarm that never really ran;
  the branch `deploy` feeds the Kubus server.

## 2026-12-07 – Update without manual work and rollback path (card C1C8F813)

- **Decision:** As long as the secret `<STACK>_smtp_pass` exists, `update.sh` mounts it via
  `deploy/swarm/stack.smtp-pass.yaml`; the one-time takeover thereby takes the password too. Replaces the point
  of 5.12. (“The Swarm stack no longer mounts `<STACK>_smtp_pass`”). New installations do not have the secret.
- **Reason:** Assignment of 7.12. “update without manual work” („Update ohne Handarbeit“): without a password no confirmation mails and
  no send would go out after the update until someone enters it in administration. Whoever rolls out the stack (also new scripts) must
  mount the additional file the same way.
- **Decision:** `update.sh` creates the missing key before it changes `.env` or the stack. Compose aborts
  without `NEWSLETTER_ENCRYPTION_KEY` with instructions (Compose has no update script that could generate it).
- **Decision:** Rollback path without restoring the database: Swarm `update.sh --rollback`, Compose old tag with
  `NEWSLETTER_MIGRATE_ON_START=aus` (for this `compose.yaml` passes the variable through). The commands `campaign`,
  `benutzer`, `import` of the old image do not run in this case; administration and assistant are enough for sending.
- **Reason:** The old image is published and can no longer be changed; migration 14 takes away nothing it
  needs. Evidenced with `scripts/update-probe.sh` (`docs/abnahme/update-probe.md`).

## 2026-12-07 – Tenants stage 2: several customers (card 6C8D35D0, concept `docs/konzept/mandanten.md` §8)

- **Decision:** The chosen customer is not in any session, but goes along with every request (`X-Mandant`, for the
  CSV download `?kunde=`) and is checked against the membership every time. Every tab remembers its choice.
- **Reason:** Two tabs with two customers must not switch each other; otherwise an input ends up with the
  wrong customer.
- **Decision:** Access to a customer is its own row (`mandant_mitglieder`); the permissions come from the
  groups of this customer, superadmins have all everywhere. New permission `kunde.verwalten` (colour, texts, addresses,
  website connection). Whoever creates the first administrator on the server makes them superadmin; the migration makes the
  oldest person with „Benutzer verwalten“ one. If with only one customer someone blocks the last superadmin, the
  role passes to the blocking person.
- **Decision (protection between customers):** Whoever sets up a mail server reads all mails through it. Therefore
  setup and sign-in links of superadmins and of persons with several customers always go via the first customer.
  Only superadmins and the command line may connect an existing account with a further customer; there is
  no new link then, only a notice mail. As soon as there are several customers, a
  customer administrator neither blocks nor “links” superadmins or persons of several customers.
- **Known limit:** A malicious customer administrator can create an account for someone else's address in advance, which a
  superadmin later connects elsewhere. Customer administrators are therefore persons of trust, not self-service.
- **Decision:** Only the first customer falls back to the environment's values (texts, feedback, check addresses,
  the assistant's import folder). For further customers, empty really is empty.
- **Decision:** Public pages of further customers are under `/k/<kennung>/` (path instead of own address: no
  DNS, no certificate, no proxy entry per customer). The identifier stays when renaming, so that links in
  sent mails remain valid. Passkeys and setup links stay under the one address.
- **Decision:** Website sign-ups keep their one address `/api/website/anmelden`; the customer is the one whose
  key matches the signature. The PHP library stays unchanged. `NEWSLETTER_WEBSITE_KEY` and
  `NEWSLETTER_TURNSTILE_SECRET` are taken over once for the first customer, after that administration applies.
- **Decision:** The assistant gets `kunde` on every tool and the tool `kunden`. If there is only one
  permitted one, no value is needed; otherwise it asks instead of guessing.
- **Decision:** Key change as in §5; in Swarm `update.sh` mounts `stack.schluessel-alt.yaml` as long as
  `<STACK>_encryption_key_old` exists (the same pattern as with the old outbox password).
- **Decision:** The migration is called `0020`: the open branch `k6/deploy-niveau` brings its own `0014`, which must be
  renamed next to the existing one; 0015–0019 stay free for that.
- **Rollback path:** Migration 20 only adds. The image before it, however, does not separate customers: go back to it only as long as there is
  exactly one customer, otherwise a newsletter would get the recipients of all customers.

## 2026-12-07 – Customer visible, colour selectable (acceptance of card 6C8D35D0)

- **Decision:** Whoever has several customers sees the active customer on the phone in the header bar and in the dialog
  „Benutzer einladen“. With only one customer both stay as before.
- **Reason:** Otherwise inputs or access end up with the wrong customer; with one customer the name would only be filler.
- **Decision:** Accent colour via the browser's colour field next to the code, without an own colour picker.
- **Reason:** Present on phone and desktop, no additional code; the contrast is adjusted as before in `theme.rs`.

## 2026-12-07 – Merge of k6/deploy-niveau into `main`, two or three questions

- **Decision:** Lino on 7.12. 18:35 (question B9E36E71): merge PR #24. Replaces “only after the send” of 6.12.
- **Decision:** `setup.sh` asks under Compose for address and first person, in Swarm additionally for the database. No more
  SMTP questions and no SMTP options.
- **Decision:** `deploy/compose/update.sh` creates the missing key and on rollback sets
  `NEWSLETTER_MIGRATE_ON_START=aus`, on the next update `an` again. Replaces “Compose has no update script” (7.12.).
- **Reason:** The setup scripts from both branches are merged; what `main` has put into administration,
  the script does not ask again.

## 2026-12-08 – Database as with Todolino: details in `.env`, only the password as a secret, without TLS (card 6A89D576)

- **Decision (Lino, 8.12.):** `DB_HOST`, `DB_PORT`, `DB_NAME`, `DB_USER` in `.env`, password in the secret
  `<STACK>_db_password`, no TLS, `--db-tls` is dropped. Replaces for Swarm the entry of 4.12. “The whole
  database URL as one secret”. The names of the secrets are in `.env` as `*_SECRET`; `settings.sh --secret-file`
  creates a new one for changing.
- **Reason:** `setup.sh` demanded TLS, the program is built without TLS: the migration aborted. The connection could
  not be changed because the secret is not readable.
- **Decision:** `update.sh` converts the existing state in a one-off service with Docker socket (only there is a secret
  readable); it outputs host, port, name and user, the password goes only by pipe into the new secret. For the
  rollback to the image before, the old address stays mounted without additions (`stack.database-url.yaml`).
- **Decision:** If the migration fails, `update.sh` restores the old tag in `.env`; otherwise the
  next run would report „läuft bereits“.

## 2026-12-08 – Change a recipient's address (card 4C5531D9)

- **Decision:** As in the technical concept: the new address needs the confirmation mail, until then the
  old one applies. No second confirmation way: the same link, the same page, plus the column `contacts.request_email`.
- **Reason:** Staff never set anything active without confirmation.
- **Decision (after acceptance):** The change does not rewrite sign-up and consent. Old and new address
  are recorded with time and IP of the confirmation in `email_changes` and in the recipient's history; the log stays
  without addresses. The rows belong to the contact and are deleted with it.
- **Reason:** Otherwise it would be lost where the person came from and where earlier newsletters went.
- **Decision:** Never confirmed addresses are replaced immediately. Unsubscribed and cleaned ones get no new
  address; an open change is discarded by entering the previous address (button in the single view).
- **Reason:** With “unconfirmed” there is nothing that would have to remain valid, and a rollback to the previous image can
  thus not activate an unconfirmed address. A new address must not undo an unsubscription.
- **Decision:** No quantity limit per recipient for this mail.
- **Reason:** Only signed-in persons with their own permission, every change is in the log; the 15-minute lock
  of the public sign-up would block correcting a typo.
- **Decision:** “Undeliverable” only counts sends since the last confirmation.
- **Reason:** Otherwise the new address would stay marked as undeliverable until the next newsletter goes out.

## 2026-12-08 – Setup and rollout: rework for acceptance (card 6A89D576)

- **Decision:** The database part of `setup.sh` is that of Todolino (`origin/deploy`): host, port, name,
  user, secret name, `select 1` in `mariadb:12.3` before creating, „Trotzdem fortfahren?“, `--skip-checks`, an
  existing database secret stays. Not taken over is `CHECK_NETWORK`: the newsletter stack depends on no
  foreign network, the value would have no effect.
- **Reason:** Template rule (Lino, 8.12.); a wrong password only showed in the migration job.
- **Decision:** `update.sh` repeats `docker stack deploy` and the calls on the migration job only on “update out
  of sequence”, at most five times; every other error aborts immediately and names the next command.
- **Reason:** Swarm itself writes to the service during an update; a new attempt reads the state anew.

## 2026-12-09 – Concept several newsletters, `.env` and login (cards 5E69F4C5, 6F928B30, 601B1325)

- **Decision (Lino answered all five questions as recommended on 10.12., concept accepted on 10.12. 08:20; `docs/konzept/mehrfach-newsletter.md`):** The newsletter is a
  list below the customer (`newsletters`, `abos`); the existing data becomes „Newsletter 1“. In the user interface the
  issue is called „Versand“. Permissions per newsletter via `gruppe_newsletter`. No third tree, no second permission solution.
- **Reason:** Lino 9.12. “not only for exactly one newsletter, everything that makes sense adjustable via PWA” („nicht nur für genau einen Newsletter, alles was Sinn macht per PWA anpassbar“); the groups
  and customers from stage 1/2 already carry the permissions.
- **Decided (Lino 10.12., answer 1):** The login takes over look and flow of thermoctl-fleet; passkey stays the
  only way, password and authenticator code do not come back (the entry of 4.12. “passkey only” still applies).
- **Decision:** Texts, logo, accent colour, website key and Turnstile apply per newsletter (preset from the customer);
  they are no longer in the environment (one-time takeover as with mail servers). The `.env` holds only 8 start entries plus 4
  special cases; replicas, limits, image and log level are fixed in the stack, the public assistant access is a switch
  in administration, the proxy network is detected (section 8 of the concept, second version).

## 2026-12-10 – Multiple newsletters stage B: `contacts` stays the source for now, `abos` follows (card 213FDC95)

- **Decision:** Migration `0021` only adds (`newsletters`, `abos`, `gruppe_newsletter`, `campaigns.newsletter_id`,
  `user_groups.alle_newsletter`). „Newsletter 1“ per customer and the copying of `contacts` to `abos` is done by
  `newsletter::abgleichen` directly after the migrations under the same lock (`Store::migrate`); after that
  check counts run (contacts = subscriptions per customer, status, token, every issue with a newsletter), on a deviation the
  migration job aborts. Every write place on persons updates the subscription in the same transaction (`abo_abgleichen`).
- **Deviation from the concept (section 3, step 6):** There `abos` becomes the source and `contacts` is mirrored. In
  stage B no way reads from `abos` yet; turning the source around would have anticipated all read and write ways (stages C and D).
  The direction reverses with stage C. Reason: less risk on the running installation, the
  rollback path stays trivial because the previous image keeps writing `contacts` and every update (also after a rollback)
  reconciles `abos` anew (only customers with exactly one newsletter).
- **Decision:** The copying is only once in the program (not additionally in the SQL migration). Reason: two
  versions of the same logic drift apart.
- **Decision:** `cleaned` stays on the person, in the subscription it says „abgemeldet“; `abos` also carries IPs and the open
  request (`request_*`), so that no proof of consent is lost.

## 2026-12-11 – `.env` only for what must be fixed before startup

Decision: Texts, colour, addresses and switches are in the database. Newsletter 1 and customer 1 take over the
values of the environment once (markers `env_uebernommen` and `angaben_uebernommen`); the switches of the installation
(assistant access, photo sources, additional proxies) are in the table `einstellungen` (migration 0022) and
are held in memory, so changes apply without a restart (one replica).
- Private networks automatically count as proxies; `NEWSLETTER_TRUSTED_PROXIES` is only a takeover source.
- The takeover variables stay passed through in the stacks (like `SMTP_*`), so that the update sees them; removal
  in a later clean-up version.
- The browser E2E run of the texts instance has its own database `browser_texte`, because two instances with
  different texts would otherwise fill the same takeover contradictorily.
- Rework after acceptance (11.12.): `.env.example` contains only start values (15 instead of 60 assignments); contents,
  addresses, switches, fixed values and legacy are no longer in the template and menu of `settings.sh`. The stacks
  pass them on with default values (takeover on update, special cases). Taken-over proxy networks without the
  automatically detected private networks. Open (clean-up version): remove legacy variables and setup options.
  Table: `docs/abnahme/env-variablen-tabelle.md`.

## 2026-12-11 – Rework for acceptance of stage B (card 213FDC95)

- **Lock “second newsletter → rollback refused” (Lino's answer 5) belongs to stage D** (card 326E3BDA, page
  „Newsletter“ with creation). Only there can a second newsletter arise; then `update.sh --rollback`
  gets the lock, the create dialog the warning and `update-probe.sh` the run “create second newsletter → rollback
  refused”. In stage B there is no way to a second newsletter, so nothing to lock.
- **(Comment in `0021` says “under the same lock”; do not change it, that would change the checksum of the migration.)**
- **Check counts run under the migration lock and with three attempts.** In Swarm, during the update old
  replicas still write `contacts` without `abos`; a single reconciliation could miss a simultaneous sign-up. The job
  reconciles up to three times anew before it aborts; the message names the next step (run again, rollback path,
  backup).
- **Report before the migration:** `Store::migrate` writes „Kontakte je Status“ into the log before migrations run.
- **Update probe:** Old data now also contains unsubscribed and cleaned; an old confirmation link is called after update and
  rollback (`/api/bestaetigen`).

## 2026-12-11 – Page „Server“ with several replicas, `settings.sh` only with effective values (card 11D4B3AD)

- **Decision:** Every replica rereads the installation's switches every 2 seconds from `einstellungen`. Supplements the
  entry “`.env` only for what must be fixed before startup” (there: one replica).
- **Reason:** Smallest way without a new service: one query with four rows, and the switches stay readable for every request
  without database access. One replica stays the default (throttling counts per process).
- **Decision:** Variables that the program only reads on the first start carry the value `start` at
  `apply` in `config-registry.tsv`. `settings.sh` shows them neither in the menu nor in `--list` and rejects `--set`, also the
  replacement of website key and Turnstile secret. `--check` and `--unset` still know them, `setup.sh` may set them
  during setup.
- **Reason:** A value that can be changed and has no effect is misleading; the same table stays the
  only place.

## 2026-12-10 – Lino's answers to the five questions on multiple newsletters (cards 5E69F4C5, F083C570)

Lino 10.12., 06:44–06:46, all five as recommended (concept section 11):
1. **Login:** Look and flow of Fleet, **passkey stays the only way**; no password, no authenticator code.
2. **Terms:** In the user interface the list is called „Newsletter“, the single issue „Versand“ (in code still `campaigns`).
3. **Confirmation per newsletter:** Every sign-up gets its own confirmation mail, even for a known address.
4. **Unsubscribing:** The link unsubscribes only from this newsletter; the page then offers „Auch von allen anderen abmelden“.
5. **Rollback path:** The simple rollback applies only until the second newsletter (warning on creation), after that only via the
   backup. Stage D builds the lock (entry of 11.12.).

## 2026-12-12 – Internal tuning knobs are fixed; stacks pass contents through empty

- **Decision:** Image, replicas, CPU/memory, `RUST_LOG`, `NEWSLETTER_SEND_MAX_ATTEMPTS`,
  `NEWSLETTER_SEND_POLL_MS` and `NEWSLETTER_TURNSTILE_VERIFY_URL` no longer come from the environment. The tests
  set log, tick and check address only in the E2E build (feature `e2e`). Replaces the half-sentence “overridable only for special
  cases” of 11.12. (concept multiple newsletters 8.2: **F**).
- **Decision:** The stacks pass takeover values for contents and switches through without a default value; an empty
  variable counts as not set (before, an empty text aborted the start).
- **Reason:** With default values the program warned on every installation from the second start on.

## 2026-12-10 – Sign-in looking like thermoctl-fleet (card 601B1325)

- **Decision (Lino, 10.12.):** Only the look of Fleet, the passkey stays the only way. No password,
  no TOTP.
- **Reason:** Supplements “Sign-in only by passkey” of 4.12.; a second way would be a second target for attack.
- **Decision:** Lock with Fleet's values: per address 5 failed attempts in 15 minutes → 15 minutes, per account 50
  in 24 hours → 60 minutes with a mail to administration. Counting happens in the program's memory (one replica, a
  restart lifts locks). The link by e-mail also works during the lock.
- **Reason:** Same behaviour in both systems; nobody is locked out for good.
- **Decision:** Every failed attempt shows the same sentence („Anmeldung fehlgeschlagen. Bitte Passkey prüfen
  oder einen Link per E-Mail anfordern.“), also a cancel in the device's dialog.
- **Reason:** From outside it is not recognisable whether an account exists; the next step is always the same.
- **Decision:** The re-confirmation is valid for 5 minutes, a fresh sign-in counts towards it. It is needed for
  persons, groups, permissions, settings, mail servers, own passkeys, the own sign-in address and the download
  of the recipient list; not for writing and sending newsletters (for that there is the test mail with code).
- **Reason:** These are the ways on which an open session gives away permanent access or all addresses.
- **Decision:** The device list only names the kind of device (Mac, iPhone, Windows PC …) and the last use,
  no IP address and no browser identifier. Fleet (card DE463E28) has no such list yet; the state is recorded there
  as a comment.
- **Reason:** Enough for recognition, stores nothing additional about the person.
- **Decision:** A new sign-in address only applies after the click in the mail to the new address (60 minutes),
  until then the old one applies.
- **Reason:** As with a recipient's address change; a typo locks nobody out.
- **Decision:** When setting up via the link, the page no longer asks for a device name; the passkey is named after
  the kind of device and can be renamed under „Mein Konto“.
- **Reason:** One step less to the first sign-in.
- **Decision:** Migration 0023 (main has meanwhile taken 0021 and 0022).
- **Reason:** Both branches ran at the same time; renumbered when merging on 11.12.

## 2026-12-11 – Sign-in page without lines, customer switcher with arrow spacing (cards 601B1325, 6C8D35D0)

- **Decision (Lino, 11.12.):** On the sign-in page „Ein guter Eindruck.“ and „Ein klarer Überblick.“ are dropped;
  „Ihre Newsletter.“ stays.
- **Decision:** The customer switcher in the sidebar uses the own arrow (`feld-auswahl`) like the other
  select fields, the system arrow sat too close to the edge. The browser E2E checks both.
- **Reason:** One solution for select fields instead of a second one; with the merge of PR #34 the sign-in migration
  exists as 0023 (0021, 0022 taken by main).

## 2026-12-11 – Stage E: permissions per newsletter (card 439689C7)

- **Decision:** One central check (`src/rechte.rs`) delivers per person and customer a `Zugriff` and per permission an
  `Umfang` (all newsletters or a selection). Customer permissions always apply to all, superadmins have everything, several
  groups result in the union. All queries on contacts, subscriptions and sends get their filter from the scope.
- **Reason:** A single place where “may person P do this for newsletter N” is decided can be tested; the
  source scan in the matrix test finds every new query without a filter.
- **Decision:** An object outside the scope returns 404 („gibt es nicht“), not 403.
- **Reason:** Otherwise the answer alone would reveal that the send or the person exists at another newsletter.
- **Decision:** Unfiltered queries are only allowed with `// nl-frei: <Grund>`; the scan fails otherwise.
- **Reason:** The exception is visible and checkable instead of arising unnoticed.
- **Decision:** `newsletter.bearbeiten` and `newsletter.verwalten` only come with stage D (page „Newsletter“).
- **Reason:** Before that there would be no permission with a consumer; dead permissions would only confuse.
- **Decision:** Creating a contact and import check the permission for the target newsletter; subscriptions in a second newsletter
  are only created by stage C/D. „Heute gesendet“ and the mail server limits stay per customer.
- **Reason:** The mail server's limits apply jointly to all newsletters of a customer.
- **Decision:** Recipients of an approval are the subscriptions of the campaign's newsletter, as soon as the customer has more than one
  newsletter; with one newsletter it stays with `contacts`.
- **Reason:** The mirror of stage B only applies with exactly one newsletter.
- **Decision:** The update probe now checks against the highest migration number in the repo instead of a fixed `21`.
- **Reason:** Since migration `0022` the probe aborted on `main` in the rollback step.

## 2026-12-11 – Stage E, rework after acceptance (card 439689C7)

- **Decision:** The user interface saves a group's permissions and newsletter selection with **one** request
  (`POST /verwaltung/api/gruppen/{id}/rechte` with optional `newsletter`); the server writes both in one transaction.
  The route `/newsletter` now also requires the re-confirmation.
- **Reason:** Two requests could half succeed: new permissions then applied to all newsletters.
- **Decision:** The group view always shows the newsletter selection (as soon as the customer has several newsletters), separates the
  permissions into “only for the chosen newsletters” and “for the whole customer” and states in one sentence what members see
  (design 18/19).
- **Reason:** Otherwise one believes that „Mailserver“ or „Gruppen verwalten“ are also limited to one newsletter.
- **Decision:** The source scan checks all files under `src/` (without the test part); the previously unchecked queries (58 places)
  now carry `// nl-frei: Grund` (send level after a check, public ways, system runs, customer level).
- **Reason:** The MCP and import ways run their queries in `versand.rs`, `store.rs` and `import.rs`.
- **Decision:** If a tool with `id` additionally names `newsletter`, the send must belong to this newsletter,
  otherwise it is rejected („gehört zu einem anderen Newsletter“).
- **Reason:** The parameter was offered but silently ignored.
- **On `newsletter.bearbeiten` / `newsletter.verwalten`:** Still stage D; the decision about a follow-up card lies with the brain.

## 2026-12-12 – Mail server: password applies per destination, destinations limited (card D69E9A58)

- **Decision:** A stored mail server password only applies to the server, port and user for which it was entered
  (also not when switching to “without encryption”). If one of them changes without a new password, it is
  deleted; the user interface shows „fehlt“ and demands it anew.
- **Decision:** The administration accepts no mail server destinations on the own machine or in private networks (also
  not via names that resolve there), on creating, changing and before the test mail. Exception only with the
  test hook `NEWSLETTER_MAILSERVER_INTERN=an` (tests with Mailpit): like the other fixed values (entry of 12.12.)
  only the E2E build reads it, the delivered program never; it is not in stacks, template and registry and
  not in the administration.
- **Reason:** No switch in the administration and none in operation, so that no customer administrator and no
  accidentally set value can flip it. The takeover from `SMTP_*` on first start stays unaffected
  (operator input, no customer intervention).

## 2026-12-12 – Mail server in the own network: release by the operator, destination bound to the connection (card D69E9A58, rework)

- **Decision (replaces “no switch in operation” of the same day):** The operator (superadmin) releases on the page
  „Server“ the switch „Mailserver im eigenen Netz“ (`interne_mailserver` in `einstellungen`, applies immediately, with
  a confirmation prompt, takes effect on all replicas after at most 2 seconds). It applies to the whole installation. Without release
  the program only accepts public destinations. Customer administrators without the superadmin right neither see nor change it.
- **Reason:** A relay in-house (Postfix in the same Docker network) is a common mode of operation; without a way there the
  lock would be a dead end for the operator. The decision lies with the operator, not with a customer.
- **Decision:** The destination is checked on every send, not only on setup (campaign send, test mail
  and all confirmation mails). The name is resolved once, the check applies to this address, and the connection
  goes to exactly this address (the certificate is still checked for the name). Thus “first public, then
  internal” via DNS (rebinding) does not help. A blocked send waits (`SendError::Wartet`, see below): nothing goes out,
  the newsletter stays put, after the release it continues.
- **Decision:** An already stored mail server in the own network stays editable as long as server and port
  stay the same (label, sender, limits, user). A new or changed destination is checked.
- **Decision:** Further blocked ranges: IPv6 NAT64 `64:ff9b::/96`, 6to4 `2002::/16` and IPv4-compatible
  `::a.b.c.d` with the embedded IPv4 address, site-local `fec0::/10`.
- **Decision:** The form „Mailserver“ requires the password anew as soon as server, port, user or
  encryption (“none”) are changed: hint „bitte neu eingeben“ instead of „Leer lassen“, no placeholder
  „gespeichert“, saving without a password stays off. If it is missing afterwards nevertheless, the form reports a warning instead of „ist
  gespeichert“ in green.
- **Consequence on update:** Whoever uses a mail server in the own network (also one that was taken over from
  `SMTP_*` on first start) must switch the switch on once after the update; until then nothing goes
  out via it (sending stays put, the administration says why). The test hook `NEWSLETTER_MAILSERVER_INTERN` stays
  only in the E2E build and changes nothing about this.

## 2026-12-13 – Waiting send: blocked destination and missing password consume no attempts (card D69E9A58, rework 2)

- **Decision:** A blocked destination (mail server in the own network without release) and a missing password are no
  longer a temporary error, but an own state `SendError::Wartet`. The send stays `pending`, the
  attempt counter is taken back, `max_attempts` never applies, and all open sends of the newsletter wait with it
  (pause 2 minutes, one entry per newsletter instead of per recipient). The newsletter does not end in error.
- **Reason:** With `Temporary` the four attempts were used up after about 36 minutes, after that every send was
  finally on `failed` without a way to send again. That contradicted the promise “stays put, continues after the
  release” and locked the operator out after the update (K5).
- **Decision:** The reason is in `last_error` with the prefix „Wartet: “ and comes in the report as `wartet`. The
  administration shows it on the send page and as a warning in the overview (with the way: „Server“ or
  „Mailserver“). If the operator releases the destination or someone enters the password, the waiting
  sends are woken within a few seconds instead of only after the pause.
- **Reason:** “The administration says why” must also be true without looking into the log. Temporary stay
  connection and 4xx errors as well as a name that cannot be found; they consume attempts as before.
- **Decision (rework 3):** The waiting text in `SendError::Wartet` only names reason and way. The sentence „Der Versand
  wartet … Danach läuft er von selbst weiter.“ is only where a send really waits (send page, overview, for
  every waiting newsletter). A test mail waits for nothing; its message asks to send it again after the change.
  The reason is on all open sends of the newsletter, not only on the one that ran into the block.
- **Reason:** The same text otherwise appeared in the test mail message and promised a continuation there that does not exist.
- **Decision (rework 4):** On waking (release by the operator, password entered, mail server
  changed) the note „Wartet: …“ is cleared on all woken sends, also if their deadline was already due.
  If a send waits again, the next attempt sets it again.
- **Reason:** Otherwise send page and overview reported „Der Versand wartet …“ until the last mail, although it was long running.

## 2026-12-13 – Sign-in to the administration lasts longer (card A76DB4DA)

- **Decision:** A session ends after 8 hours without use (before 30 minutes), at the latest after 24 hours
  (before 12), even with constant use. The cookie gets `Max-Age` equal to the maximum duration (86400 s) instead of a
  pure session cookie; so the sign-in survives closing the browser and the PWA on the iPhone.
  `HttpOnly`, `SameSite=Strict`, `Secure` (with https) and the path stay.
- **Reason:** Lino (13.12.): sessions in the PWA should last at least 8 hours. The maximum duration prevents
  a once stolen cookie from being valid permanently; the cookie does not run longer than the session on the server.
- **Stays:** re-confirmation by passkey for delicate changes (5 minutes), session list with „Abmelden“, blocking
  and setup link end all sessions immediately (the session is checked against the user on every request),
  OAuth access for assistants unchanged.
- **Clean-up:** On sign-in, sessions that have only expired by idling are deleted too (otherwise they stayed up
  to 24 hours in the table); the session list in the account only shows sessions that have not yet expired by
  idling.
- **Security review:** A stolen cookie is now usable for up to 24 hours instead of 12, after 8 hours of pause
  no longer. Against this: cookie not readable by script, only sent over https, never to other sites
  (`SameSite=Strict`), token with 256 bits of randomness and stored only as a hash, new token per sign-in (no
  session fixation), passkey confirmation before changes to access and addresses, blocking takes effect immediately. Open limit:
  The session is not bound to the device or address; whoever has the cookie is signed in until the person ends the
  session in the account.

## 2026-12-13 – Confirmation prompt before every mail from the administration (card C7D02F07)

- **Decision:** Every administration action that triggers a mail asks first. After validation the server checks the
  header `X-Mail-Bestaetigt: ja`; if it is missing, it answers `428` with the details of the mail (to whom,
  subject, sender, validity of the link) and creates nothing, sends nothing. The user interface shows for this a
  shared dialog (`MailBestaetigung.svelte`, server `src/mailfrage.rs`) and repeats the same request after “Yes”
  with the header. „Zurück“ leaves all inputs in place.
- **Reason:** The question must also apply to calls that do not come via the user interface; a pure frontend question
  could be bypassed and would need own state per action. With the header it stays a request-response loop.
- **Decision:** Seven actions: invite user, send link, change sign-in address, add recipient
  (also resend confirmation mail), change recipient address, test mail for a newsletter and test mail of a
  mail server. The two test mails were not on the card; they also send a mail from an action.
- **No second question:** „Versand freigeben“ already has the prompt with the code from the test mail; there the
  button now names the number of recipients („An n Empfänger freigeben und versenden“). „Fortsetzen“ is already approved,
  the import sends no mails. Not affected: sign-up on the website, unsubscribe link, account lock, send report
  and the self-requested link on the sign-in page.
- **Decision:** A double click sends only one mail: the user interface disables the button, the server treats the same
  action of the same person for the same customer and the same target as done for 3 seconds (response 200
  `schon_gesendet`). If the action fails, the lock is released immediately. The memory is in the process; with several
  instances the server does not catch a double click on different instances, the button lock stays.
- **Decision:** If the address already has an account at another customer, this is only in the question for superadmins
  („nur ein Hinweis, kein neuer Link“). All others may not connect the account; for them no mail goes
  out, so there is no question (see the rework below).
- **Reason for the 3 seconds:** Long enough for double click and repetition by the browser, short enough that a
  deliberately second mail (e.g. after a changed address) does not get stuck. With the mail server test a changed
  destination (host, port) counts as a new action.

### Rework for acceptance (card C7D02F07, 13.12.)

- **Decision:** The prompt only comes when a mail really goes out. The server says the outcome beforehand, without
  changing anything (`benutzer::einladung_fall`, `Store::adresse_fall`, status of the contact), and then does not ask:
  invitation of a person who already belongs to this customer, is blocked or whose account at another customer the
  person may not connect (the response is the message right away); „Neue Adresse verwerfen“ (the previous address with an open
  change, it sends no mail); adding a recipient when the address is already confirmed.
- **Reason:** The question announced mails that never came („Jetzt geht eine E-Mail raus“, then „schon einen Zugang“).
  Whoever does not administer all customers learns nothing new from this: the message came before too, only after the “Yes”.
- **Decision:** The hint text follows the case. Changing the address of a signed-up recipient: the newsletter goes
  to the previous address until confirmation (named with address). Never confirmed address: is replaced immediately (that is how
  `adresse_aendern` behaves). Adding a recipient: new address or already entered but not confirmed.
- **Decision:** Details: the button for the link is called „Link schicken“; the dialog text says „Erst wenn Sie … wählen,
  geht die Mail raus; bis dahin ändert sich nichts“ (with the test mail nothing is „angelegt“); a repeated test mail
  within the lock period reports „schon unterwegs“ instead of „an undefined“.

### Rework, second round (card C7D02F07, 13.12.)

- **Decision:** „Empfänger hinzufügen“ names the true status of the address. Unsubscribed: „Diese Adresse hat sich
  abgemeldet. Die Bestätigungs-Mail lädt sie ein, sich wieder anzumelden.“ Cleaned: „… wurde bereinigt. Die
  Bestätigungs-Mail versucht es noch einmal.“ Only waiting is called „noch nicht bestätigt“.
- **Decision:** If the limit per recipient applies (at least 15 minutes between two confirmation mails, at most 5
  in 24 hours; `notify`), no mail goes out, so the server does not ask (`Store::bestaetigung_gesperrt` checks
  the same rule as `notify`, without changing anything). The response carries `"grund": "sperrfrist"` (or `"angemeldet"`),
  and the user interface says it: „… steht schon in der Liste. Es geht keine weitere Bestätigungs-Mail raus: Zwischen zwei Mails liegen mindestens 15
  Minuten, und je Adresse gehen höchstens 5 in 24 Stunden“ instead of „ist bereits eingetragen“ (the text names both
  limits, because the response does not reveal which applies; it claims nothing about the time since the last mail). The sentence “The prompt only comes when a mail really goes out” thereby also applies here.
- **Decision:** One's own previous sign-in address in the account (also in different spelling) is rejected before the prompt
  („Das ist schon Ihre Adresse.“).
- **Reason:** The question must not say anything false about the recipient and must not announce a mail that does not come. The
  prompt for an address that another access owns stays: there the response is intentionally meant to reveal nothing.

## 2026-12-13 – HTML preview of the mail on the send page (card FF6A109B)

- **Decision:** The server builds the preview with the same structure as the send (`campaign_mail`, via
  `versand::vorschau_mail`), only with a placeholder token in the unsubscribe link. The HTML lies briefly (60 minutes) in
  the program's memory (60 minutes), bound to the requesting person, and is loaded as an own document under
  `/verwaltung/vorschau/<zufall>` into an `iframe` with an empty `sandbox`. This document carries its own
  policy (`default-src 'none'`, styles in the document, images only `https:`, no forms, `sandbox`). The
  user interface's policy gets `frame-src 'self'` for this. Requesting (`POST /verwaltung/api/versaende/vorschau`)
  needs `versand.lesen`; a newsletter is checked for customer and scope as with `versand_einzeln`.
- **Reason:** `srcdoc` inherits the user interface's strict policy; then embedded styles and images would be missing. An
  own document can set it separately. The browser call cannot send the header `X-Mandant`, therefore
  two steps (request with customer and permission, fetch with session and person). In memory instead of in the database,
  because an unsaved preview should leave nothing behind; with several replicas (today one) the request would have to
  hit the same replica.
- **Decision:** `<base target="_blank">` is inserted into the preview HTML, otherwise it stays the sent mail.
  Reason: clicks on links thus do not load in the frame; the sandbox without pop-ups lets them go nowhere.
- **Decision (rework):** The same content of the same person gets the same address (the period is extended);
  per person at most 12 previews apply, in total 2000, above that the newest displaces the oldest. There is no
  rejection („Zu viele Vorschauen“) any more. The user interface only requests anew when number, subject, text, HTML or
  mail server change (`$derived` key), not on every progress query of the running send.
- **Reason:** With a running send the page fetches the state every 5 seconds; each of these queries occupied a
  slot, after 200 slots everyone got a 429. The mail server belongs to the key because sender and footer come from
  it. „Handy“ is at most 390 pixels wide and adapts to the window, „Rechner“ stays 720 pixels wide
  and can be swiped sideways, so that the choice changes something on the phone.

## 2026-12-14 – Overview before creating in `setup.sh` (card EF49591A)

- **Decision:** The whiptail interface from card 1EC18CA9 (`deploy/swarm/lib.sh`) stays. Added is what
  was missing compared with the setup menu of the Formular-Backend: after the two or three questions an overview in which every
  value can be changed before anything is created. No new questions. Only in the dialog; in line mode and with
  `--yes` the flow stays the same.
- **Decision:** An invalid e-mail address and an empty password are asked anew in the interactive run; from an
  option (`--admin-email`) they still abort.
- **Decision:** Website key and Turnstile secret are not asked: they belong in the administration
  (entries of 6.12. and 11.12.); the file options stay for runs without a dialog.
- **Reason:** The summary so far was only text behind the dialog „Anlegen?“, a typo meant: start over.
- **Rework for acceptance (14.12.):** If the database check fails, the dialog explains the cause and leads
  back to the overview („Ändern“), after that the check runs without a new prompt; for this the check is directly after the
  overview. The fields are named as in the Formular-Backend (DB-Host, DB-Port, DB-Benutzer). „Trockenlauf“ in the overview
  calls the same script with `--dry-run --no-deploy`: it shows what is created, not the dry run of
  `update.sh` (which describes an existing system). Line mode stays as before.

## 2026-12-14 – Audit reports in the public repo only with status (card 8A8DE0F1)

- **Decision:** The audit report of 03.12. comes onto `main` with an addendum that names F1 to F6 as fixed
  and gives the tests as evidence. A report with open, confirmed gaps does not come into the repo.
- **Reason:** The repo is public; without status the old report reads like a list of open gaps.

## 2026-12-14 – Swarm: preferred node with own service and own port, fallback as replacement (card 538EB068, rework)

Replaces the solution with preference and watchdog from PR 55 (the entry for the part “preference, watchdog” is further below as
outdated). The model is Todolino (`deploy/swarm/placement.sh`, `stack.pinned.yaml`).

- **Decision (Lino, card comment 14.12., 11:20 UTC):** The own port for the preferred node stays. With
  `NEWSLETTER_BEVORZUGTER_NODE` there are two services: `app-bevorzugt` fixed on this node (`node.hostname ==`) with its own
  port `NEWSLETTER_BEVORZUGT_PORT` (default 38091) and `app` on the other nodes (`node.hostname !=`) as replacement on the
  general port `NEWSLETTER_SWARM_PORT` (default 38090). The number of instances is adjustable per service
  (`NEWSLETTER_BEVORZUGT_REPLICAS` and `NEWSLETTER_REPLICAS`, 1 to 10 each, default 1). Without a node nothing changes: one
  service `app`, the Swarm distributes freely.
- **Decision:** The proxy calls the preferred port first and the general one only as replacement (`backup` in the nginx `upstream`,
  `deploy/proxy/nginx.conf.example`); if the node fails, the replacement answers without intervention, if it returns, the proxy
  takes the preferred port again by itself. The replacement runs permanently, there is no watchdog and no Docker socket in the stack.
- **Decision (Lino, card comment 14.12., 11:20 UTC):** No shared counter of the sign-in lock in the database:
  the proxy itself has a rate limit for the sign-in. On switching to the replacement the counters of the sign-in lock start
  anew (throttling, lock after failed attempts, mails per hour of the sign-in page, double-click protection are per instance in
  memory). The rate limit on the proxy stays unaffected. Nothing more is in memory per replica: the mail preview
  has been in the table `vorschauen` (migration 0024) since PR 55.
- **Decision:** `update.sh` checks before every rollout that the node exists in the Swarm, that both ports are different
  and that there is a further node for the replacement, and only reports “done” when both services are ready. If
  the entry is dropped, it first rolls out without `--prune` (the replacement takes over) and removes `app-bevorzugt` afterwards; the output
  names the port that the proxy then no longer needs. Remnants of the watchdog solution (service `node-waechter`, label
  `<STACK>.bevorzugt`) are cleared once by the next run.
- **Decision:** `setup.sh` and `settings.sh` offer the existing nodes for selection (with the hint about the proxy);
  `admin.sh` creates the administrator from any manager, even if the app runs on another node (one-off service with
  image, environment and secrets of the app); `healthcheck.sh` checks both ports and says when the replacement is working.
- **Coordination with card 582D19AF (settings.sh covers every option of setup.sh):** The four new values
  (`NEWSLETTER_BEVORZUGTER_NODE`, `…_REPLICAS`, `…_PORT`, `NEWSLETTER_REPLICAS`) are in `setup.sh` and `settings.sh` and
  do not contradict the card. The conflict (same files, order, smoke step 8 as second run) is presented on
  card 582D19AF as a comment, with the proposal to merge this change first; the brain decides.
- **Discarded:** Preference via `placement.preferences` with a watchdog service (`docker:29-cli`, Docker socket of a manager, full
  rights over the Swarm, `service update --force`, label on the node): the card's acceptance demanded the own port,
  and with two services the watchdog is superfluous (PR 55 delivered it, merged 14.12.). Also discarded: fixed binding
  with switching by a script (a dead watchdog prevented the fallback), cron job on the host (manual step on the server),
  shared lock counter in the database (the proxy already slows down).

## 2026-12-14 – Loading with placeholders in the shape of the content (card 23B1B90B)

- **Decision:** One component (`Laden.svelte`) with the shapes `liste`, `tabelle`, `formular`, `kacheln`,
  `vorschau` on the `Skeleton` building block of shadcn-svelte. Visible only after 200 ms, with “reduce motion”
  without animation; the text „Wird geladen …“ stays only for screen readers.
- **Reason:** Lino 14.12.: no mere loading text. Few shapes in one place instead of a replica per page.
- **Decision:** Until the session is there, the administration shows only the placeholder, still without navigation and
  heading. Reason: before that it is not certain whether someone is signed in and which areas the person may see.
- **Open:** The public sign-up pages (`App.svelte`, „Einen Moment bitte …“) stayed untouched on instruction.
- **Decision (rework, Lino 14.12., review 36DCB3B6):** The placeholder flies in subtly in 0.3 s
  (8 px from below, `platz-ein`); the bars pulse quietly (2.4 s, `platz-puls`) and offset against each other, so that
  not everything flickers in step. The pulsing changes the fill between 7 and 17 percent of the text colour, not
  the opacity: via opacity (1 to 0.6) it was only about 10 of 255 levels on a light background, hardly
  visible in the moving images (acceptance f-01362b63); this way it is about 24. Both are in `verwaltung.css`, the rule for “reduce
  motion” switches both off. The test checks names, duration, path and the range of the fill (6 to 14 percentage points),
  so that “subtle” becomes neither invisible nor restless.
- **Reason:** Wish for livelier placeholders without restlessness; an own name instead of Tailwind's `animate-pulse`
  (opacity down to 0.5, all bars in step).
- **Decision (replaces the earlier “no transition” rule, Lino 14.12., review 83BDF3A9: “When the contents arrive,
  it jumps too much, I find” („Wenn die Inhalte kommen
  springt es finde ich zu doll“)):** The placeholders are built in the measured size of the real content: every line
  has the height of the real text line (helper block `zeile`), table rows and cards the real height, the header line
  of the mail preview reserves the space of the phone/desktop switch, the subtitle of the settings is fixed (the
  customer name is a line „Kunde“ in the first card instead of in the subtitle). The content fades in in 0.2 s from 30
  to 100 percent opacity (`inhalt-ein`, only opacity, no movement, off with “reduce motion”).
  The placeholder disappears immediately, the cross-fade concerns only the content.
- **Reason:** The jump came from the layout (8 instead of 25 table rows, 1 instead of 2 columns, wraps on the phone), not from
  the animation; therefore first the dimensions, the fade-in only softens the hard change.
- **Decision (follow-up demand of acceptance f-c4b59d57, replaces the row counts):** Where texts wrap depending on width and font
  (overview, settings, persons), the placeholder consists of the same structure as the content: a
  shared Svelte building block (`{#snippet}`) is rendered once with the loaded data and once with sample values.
  The fixed labels are already there, the values appear as pulsing bars (`.laden-wert`,
  text transparent), buttons as grey areas; the placeholder is `inert` and `aria-hidden`. The wrapping thus follows
  every width and font by itself, also in CI. The sample values are those of a fresh setup (only name
  as sender, report off, website not connected), with persons the first card is one's own (with „Du“ and
  a disabled block button). The recipient list has 20 placeholder rows instead of 10 (the real page has 50 and reaches beyond
  every window). The card „Letzter Versand“ is the same height with and without a send.
- **Decision (follow-up demand of acceptance f-c4b59d57, re-check 1):** Warnings of the overview are below the content
  instead of above it. They are the normal case in running operation (already one undeliverable recipient triggers one), and whether
  one comes, the placeholder does not know beforehand; inserted at the top they pushed everything by 66 to 86 px. At the bottom they shift
  nothing that is already there (measured 0 px with one and with two warnings). Disadvantage: on the phone they are below the
  screen edge; the number of undeliverable recipients is still shown by the tile at the top.
- **Decision (same follow-up demand):** In the settings the label is above the value, and name, sender
  and address of the sign-up page are on one line (cut off, complete in the tooltip). How long they are, the
  placeholder does not know; with wrapping the height of the card depended on it (40 px on the desktop, 20 px on the phone). The grid of the cards
  has a column with minimum width 0, otherwise the longest address makes the card wider than the screen. The line
  „Bericht per E-Mail“ only names „aus“ or the number of addresses; the hint about „Versände“ is always below. The
  cards of the persons are no longer stretched to row height, so that one's own card with a single person is the same
  height as in the placeholder.
- **Decision:** The test measures every main view at 390, 768, 1024, 1100, 1280, 1440 and 1920 px with the data as
  the server delivers it (not adapted to the placeholder), and with deviating data: settings with very short and
  very long values, overview without a send, with one and with two warnings, persons with one and with several
  persons. The rows within the cards are measured too. At most 6 px difference between
  placeholder and content are allowed, the same everywhere, also in CI. Measured it is at most 0.6 px.
- **Limit (known):** The height of the group cards depends on permissions and newsletters and is only estimated. The card
  „Anmeldeseite ändern“ (only with the permission) has no placeholder; it is at the very bottom and shifts nothing.
- **Decision:** Persons and groups show the placeholder in two columns like the real card list (users from 768 px,
  groups from 1024 px).

## 2026-12-14 – Swarm: preferred node with fallback, replicas adjustable (card 538EB068; part “preference, watchdog” outdated)

> **Outdated:** Preference and watchdog no longer apply, see the entry before. Still valid are `NEWSLETTER_REPLICAS`, doing without a shared lock counter and the mail preview in the database.

- **Decision (Lino, 14.12.):** `NEWSLETTER_REPLICAS` (default 1) and `NEWSLETTER_BEVORZUGTER_NODE`. Replaces “one
  replica fixed” of 4.12. and 12.12.; the remaining tuning knobs stay fixed.
- **Decision:** Preference via `placement.preferences` (label `<STACK>.bevorzugt`, only `stack.node.yaml`), never
  via a binding (`constraints`): the fallback thus needs neither script nor watchdog.
- **Decision:** A watchdog service (`docker:29-cli`, manager, Docker socket) redistributes with `service update --force`
  when the node is ready and has no replica. It only runs with a node entered.
- **Reason:** Swarm does not take anything back by itself after a node returns, and distributes a single replica randomly on
  rollout. Because with `start-first` the old task still counts, on the forced rollout the new one lands on
  the empty node. Discarded: fixed binding with switching (a dead watchdog prevented the fallback), cron job on the
  host (manual step on the server).
- **Decision:** No shared lock counter in the database. Throttling, lock, mails per hour of the sign-up page and
  double-click protection count per replica; the limit for all is set by the proxy (`deploy/proxy/nginx.conf.example`).
- **Decision:** The mail preview is in the table `vorschauen` instead of in memory (60 minutes, 12 per person; the
  total limit of 2000 is dropped). Changes the part “in memory” of the preview entry.
- **Reason:** Otherwise with several replicas the frame often fetches the document from the wrong one (404).

## 2026-12-14 – Drafts and sends separated, preview next to the text (cards 62A33B41, B272715C)

- **Decision:** Two areas instead of one list. „Entwürfe“ (`/drafts`) shows everything before approval and is the
  only place with „Neuer Entwurf“. „Versände“ (`/campaigns`) shows only approved ones (running, paused, finished), newest
  first, with subject, time, state, recipients, delivered and failed; a click opens the report.
  Terms: **Entwurf** = before approval, **Versand** = from approval.
- **Decision:** New frontend paths in English (matching the planned conversion of the other paths). The old path
  `/versaende[/<id>]` stays as a redirect (draft → `/drafts/<id>`, otherwise `/campaigns/<id>`). A draft under
  `/campaigns/<id>` and an approved one under `/drafts/<id>` redirect to the right area. The API paths
  (`/verwaltung/api/versaende`) stay unchanged.
- **Decision:** After approval the person lands under Versände (report of the send) with a one-time
  feedback. Permissions as before: both areas `versand.lesen`, editing `versand.bearbeiten`, approving and
  pausing `versand.freigeben`.
- **Decision:** From 1280 px the preview is to the right of the text and stays in view while scrolling (`sticky`).
  Below that (phone, narrow windows) a switch at the top toggles between „Schreiben“ or „Bericht“ and „Vorschau“;
  this also applies to the new draft and when viewing a finished send. Both parts stay mounted, nothing is lost
  when switching.
- **Reason:** On the phone page the preview was far down and hard to find; draft and send in one list
  mixed writing and watching.
- **Addendum (acceptance f-eb74a40a):** After approval the redirect to the send replaces the history entry of the draft
  (`replace` instead of `push`): one step back leads to the list, not to a draft that immediately redirects to the send
  again. At 1280×800 the preview is so high that it stands completely in view next to the text (frame of the mail
  `100vh − 25rem`, at least 20rem), without own scrolling. The heading in the report names the completion „beendet“
  instead of „fertig“ a second time.

## 2026-12-14 – Icon: four drafts, installation only after Lino's choice (card 385C011C)

- **Decision:** Under `docs/bilder/icon-entwuerfe/` lie four motifs (envelope with dot, megaphone, issue,
  letter N) as SVG and views. Nothing is built into the program.
- **Reason:** Assignment: Lino chooses first. A paper plane was discarded because white on blue it looks like the sign
  of a messenger (no foreign brands).

## 2026-12-14 – Icon: rebuild after Lino's template (card 385C011C)

- **Decision:** Lino's template (open orange envelope with letter, speed stripes) is rebuilt as clean
  SVG: `docs/bilder/icon-nachbau/icon-gross.svg` (same image section as the template, colours measured at 55 places
  against the template, mean deviation 7 of 255), `icon-gross-eng.svg` (narrow section for the tab),
  `icon-kachel.svg` (with margin for an app tile) and `icon-16.svg` (simplified for 16 px: open envelope with
  V opening and letter, flat colours, two stripes next to the envelope). Recommendation for the tab: 16 px version at
  16 px, large version from 32 px and on the phone. The four earlier drafts stay as history; no new fan of ideas
  is created. Still nothing is built into the program, that only follows after Lino's yes.
- **Reason:** Assignment after Lino's decision (HITL 14.12.). The template PNG is deliberately not in the repo (origin
  unknown); it only hangs on the card. At 16 px gradients and speed stripes blur, hence an own
  simplified version.
- **Addendum (Lino 14.12. 18:52, change request on the review):** (1) The phone symbol gets its own background area with a margin
  all around (symbol about 68 % of the width): `icon-kachel.svg` (light) and `icon-kachel-dunkel.svg` are now full squares with
  background, the operating system rounds the corners. (2) As the Apple version there is `icon-composer/Newsletter.icon` (Icon Composer,
  four SVG layers: envelope back, letter, envelope front, speed stripes; background gradient light/dark; shadow from the
  tool instead of baked into the image). Checked with `ictool` (standard, dark, tinted, clear; previews `vorschau-*.png`) and
  `actool` (compiles without a warning). Layers without filters, so that Icon Composer reads them cleanly. Nothing is built in.

## 2026-12-14 – Icon built in (card 385C011C, assignment f-94335c87)

- **Decision (Lino, 14.12. 19:00, review 2D115D45 accepted):** The icon is built in: tab 16 px with the simplified
  version (`frontend/icon/klein-16.svg`), from 32 px the large one (`gross.svg`), phone symbol as tile with margin
  (`kachel.svg`, 180 px), manifest with 192/512 px and a “maskable” image, plus `favicon.ico` (16 and 32 px). The
  SVG sources and the Icon Composer package (`Newsletter.icon`) are now under `frontend/icon/` (before
  `docs/bilder/icon-nachbau/`, the views stay there). `make icons` generates the images into `frontend/public/icon/`
  (checked in, so that the build manages without a browser).
- **Decision:** Everything is under `/verwaltung/icon/…`, not at the root (`/favicon.ico`, `/manifest.webmanifest`).
  It is only embedded in the administration (tab, sign-in page, header) and on the assistant's sign-in pages
  (`src/oauth.rs`). The pages for readers (`/anmelden`, `/k/<Kennung>/…`) do not show it.
- **Reason:** These pages belong to the customer (customer logo, card 326E3BDA); an icon at the root would appear in the tab
  even without a `link` element, because browsers request `/favicon.ico` by themselves. The manifest starts at
  `/verwaltung/` (phone shortcut of the administration). The content policy gets `manifest-src 'self'`; without
  it the browser blocks the manifest. There is no dark image for the phone tile: web shortcuts know no
  dark version, only app symbols (for that there is `Newsletter.icon`, ready for a later app).
- **Addendum (acceptance f-94335c87):** The “maskable” image is an own version (`frontend/icon/kachel-maskable.svg`, motif at
  90 %), no longer the same file as the normal 512 px icon. Reason: the motif reached 41.1 % of the image edge from the centre, the
  safe zone for shape masks (circle) is at 40 %; now about 37 %. The test `maskable_icon_liegt_in_der_sicherzone` measures this.

## 2026-12-14 – Sign-in also with password, second step voluntary, new devices by mail code (card CE6D8F74)

Replaces “Sign-in only by passkey” (4.12.) and “no password, no authenticator code” (login point 1 of 10.12.).

- **Decision (Lino, 14.12.):** Password next to the passkey, 2FA voluntary. **Reason:** Practice staff do not yet
  cope with passkeys and are not to get stuck on 2FA.
- **Trusted devices instead of trusted IP addresses.** Practice connections change their address often, and everyone in the
  practice Wi-Fi would count as trusted. A remembered device is a random value in the cookie (in the database only the
  hash), fixed 90 days, removable under „Mein Konto“.
- **The second step is asked on every password sign-in,** also on known devices; there only the
  notice mail is omitted. The notice mail only exists for password sign-ins, not for the passkey.
- **Permissions across all customers:** password only together with the second step, otherwise passkey.
- **A link by mail does not replace the second step;** if it is active, the link also demands its code. A new
  password via the link ends sessions and assistant sign-ins and forgets all devices.
- **Lock:** Failed attempts on the password count per entered address (also without an account, so that nothing reveals whether
  one exists) and per sender address; the counting per entered address does not affect passkey and link;
  the lock of the sender address (shared internet connection) also affects the passkey and, for the link with
  a second step, the check of the app code. Codes count against the account.
- **Common passwords:** small local word list including names and customer names, no external service.
- **Secret of the authenticator app** is stored encrypted (`NEWSLETTER_ENCRYPTION_KEY`), recovery codes
  only as a hash. The code by mail is sent immediately, not via the queue: only so can the page say
  that the mail server is disturbed.
- **Emergency way without mail server:** `newsletter benutzer link` and `zweistufig-aus` on the server.
- **Addendum security review:** Running checks count for the lock too (simultaneous requests would otherwise get
  past). Whoever inherits the rights of the last operator person on their blocking and only has a password without second step
  is signed out. A new password or a new passkey via link discards pending address changes and
  older links; both disconnect connected assistants. A password stays with a new passkey.

## 2026-12-15 – Code entry in the design of the Fleet sign-in (card CE6D8F74, return from Lino)

Lino: “Code entry does not fit. There the design of Fleet is to be used.” („Codeeingabe passt nicht. Da soll das Design von Fleet.“) Template: `templates/ui/login.html` and `static/ui/auth.css|js` in thermoctl-fleet.

- **Decision:** Every code entry of the sign-in (code from the e-mail for a new device, code from the app on sign-in, on
  switching on the second step, on the re-confirmation and on the new password via link, plus the assistant sign-in page)
  is a real input field under six boxes (`Codefeld.svelte`, on the assistant page `/oauth/code.js`). On the
  sign-in pages above it is the step indicator „✓ Anmelden – 2 Bestätigen“, next to it the symbol and the way back with an arrow.
- **Auto-check only for the app code** (sign-in, assistant page): after the sixth digit it is submitted by itself, a button
  stays as a fallback. The **mail code** is not checked by itself; „Dieses Gerät 90 Tage merken“ is below the code and the
  button submits. Reason: whoever typed the code first was otherwise already signed in without seeing the checkbox. Also when switching on
  the second step and in the form „Neues Passwort“ there is no auto-check, because there the button triggers a second action.
- **Button and way back as in Fleet:** primary button with text on the left and arrow on the right, way back left-aligned without underline (sign-in page;
  the assistant page keeps its card buttons).
- **Recovery codes** (letters and digits) have their own field behind „Wiederherstellungscode verwenden“; the
  boxes only take digits. So the way without the app is preserved without bending the boxes.
- **Headings stay** („Neues Gerät bestätigen“, „Code aus der App“) instead of Fleet's „Noch ein sicherer Schritt.“: they say
  what is asked. Fleet colours (green) are not taken over; the accent is the customer's colour, light and dark.
- **No second way:** The old single-line field (`Input` with `tracking-widest`) is replaced everywhere, not left next to it.

## 2026-12-14 – Icon top left everywhere (rework on card 385C011C)

- **Decision:** The sidebar shows the newsletter icon (`/verwaltung/icon/kachel.svg`) top left instead of the
  letter tile; the customer name next to it stays. In the header bar the icon also is on the phone (before only from
  `sm`).
- **Reason:** When looking at the phone shortcut the icon top left was missing; the letter tile did not match the icon in the
  tab and on the home screen. A light version is enough: the tile has its own margin and stands on light as on
  dark ground.

## 2026-12-15 – Unsubscribed stays unsubscribed until the new confirmation (card A15787B6)

- **Decision:** A new sign-up does not change status and unsubscribe time; only the click on the
  confirmation link signs up again. The blocking period per address is the existing limit (`notify_gap`: 15 minutes,
  at most 5 mails in 24 hours); within it no further confirmation mail goes out. So since audit F2/F3
  (3.12.), now secured together by E2E `sec_abgemeldet_bleibt_bis_zur_bestaetigung`.
- **Reason:** Whoever only knows the address must neither undo an unsubscription nor flood the mailbox.

## 2026-12-15 – Double click: the second request read afterwards is no error either (card C7D02F07)

- **Decision:** If a confirmed action itself changes the situation that decides about “mail or none” (inviting,
  replacing a never confirmed recipient address), the branch without mail first checks the click of the last three seconds
  (`Klicks::doppelt`) and answers “already sent”.
- **Reason:** If the second request arrived only after the first one was saved, it reported „hat schon einen Zugang“ or
  „ist schon die Adresse“, although everything had worked. The E2E run hit this once; the tests now additionally send the second
  request one after the other.
- **Period from the end instead of from the click:** A running action stays locked, the three seconds count from its end.
  Reason: if it took longer (slow mail server, in the E2E run 3.4 s of database), the test mail went out twice.

## 2026-12-16 – Customer separation: tests with counter-check instead of empty checks (card 123A58D4)

- **Decision:** Every check “does not arrive at the other customer” stands next to a positive case with a
  confirmed contact or feedback address of the other customer (E2E `z_zwei_kunden…`, `mandanten.rs`). For every
  new case the separation in the code was briefly removed and the test seen red; only tests changed.
- **Reason:** The E2E test never confirmed `patient`, the feedback address of the first customer was never set: both
  checks would have stayed green even with broken separation.

## 2026-12-16 – Sender name without address, sidebar names the customer (card 046F640A)

Lino: “Why is the mail address up there?” („Warum steht da oben die Mail Adresse?“)

- **One check** (`mailserver.rs`) for saving, one-time takeover and hints: `<`, `>` or an
  e-mail address (word of the form `a@b.de`) in the sender name is rejected. „Praxis @ Muster“ stays allowed.
  Reason: mailboxes otherwise show “Name <address>” before the address, which looks like a forgery.
- **Existing data is not changed,** only named (card in „Mailserver“, warning on the overview).
- **Takeover with such a name:** The program does not start the first time and names the variable, as with other
  invalid values. Existing installations (takeover done) are not affected.
- **Head of the sidebar:** name of the active customer. The first is called „Standard“ by default; if it is the only one and not
  renamed, only „Newsletter“ is shown. `absender` in the session response is thereby dropped.

## 2026-12-16 – Deploy lock: update.sh and settings.sh never at the same time (card 75B24F4F)

- **Decision:** `deploy/swarm/lock.sh` (model Todolino, `scripts/swarm-deploy.sh`) takes the Swarm config
  `<STACK>_deployment-lock`; `docker config create` is atomic and applies on all managers. The holder (script, user,
  machine, PID, time) is on the config as label `holder` and goes into the message of the second run.
  `update.sh` holds the lock the whole run (except `--dry-run`), `settings.sh` only while writing the `.env`
  (rereads it under the lock, so that a tag set in the meantime is not overwritten). The rollout from
  the menu calls `update.sh --redeploy`, which takes the lock itself: no gap and no self-blocking.
- **Reason:** Both scripts write the `.env`; an update during a settings change could lose tag or values.
- **Stays lying:** After a hard abort (kill -9, machine off) the message names `docker config rm <STACK>_deployment-lock`;
  deliberately no automatic release (as Todolino). Without a Swarm manager (Compose, development) there is no lock.

## 2026-12-16 – Sharpened tests: permission matrix, source rule, deploy reconciliation (card D54C007B)

- **Decision:** A `// nl-frei:` only counts with a named check: one of the check functions, a permission in
  backticks or the beginning „Systemlauf“ or „Öffentlicher Weg“. The rule reads all files under `src/` without
  test modules (also the code behind them).
- **Decision:** Every route in `verwaltung.rs` is in the test with its permission and the exact success status; a
  route not classified makes it fail.
- **Decision:** The deploy reconciliation counts as “passed through” only the environment of the program service (including the
  additions that `update.sh` mounts), comments count nowhere, it also checks the opposite direction, and every exception
  is listed with a reason; an exception that has become unnecessary is an error.
- **Reason:** Before, built-in errors stayed green (wrong permission on the test send and in the assistant,
  commented-out variable in Compose, variable at the wrong service, code behind a test module).

## 2026-12-16 – Deploy lock reworked: one file list, abort without Docker (card 75B24F4F, acceptance f-a9172650)

- **File set of the branch `deploy`** is now only in `deploy/branch/export.sh`; workflow, `test-deploy-skripte.sh`
  and `bilder-setup.sh` use it. Reason: the workflow had its own list without `lock.sh`, the test copied
  its own along: everything green, on the server no script started.
- **Docker not reachable** (`docker version` fails; `docker info --format` ends up to CLI 28 with 0 even then,
  so it only showed in the image run of CI) is not “no Swarm”: `update.sh` and `settings.sh` abort
  with a message, as with Todolino. Only Compose, a machine without the `docker` command or with
  Docker without a Swarm manager (development) still runs without a lock. Changes the previous entry in this point only for the error case.
- **„Gespeichert“ only after actual writing:** a held lock, unreachable Docker or write errors report
  „Nicht gespeichert“, the changes stay queued in the menu, nothing is rolled out.

## 2026-12-16 – Delete sessions in one place (card 02AD964D)

- **Decision:** Every session ends via `benutzer::sitzungen_loeschen` (all of a person except at most one,
  an own one, the one to the cookie, the expired ones). A source test allows no second `DELETE` under `src/`.
- **Reason:** Ten places in two files with own SQL.

## 2026-12-16 – `setup.sh` no longer sets send report, check addresses and proxy networks (card 582D19AF, deviation D1)

- **Decision:** `--report-to`, `--test-addresses` and `--trusted-proxies` are dropped in both `setup.sh`. Old calls
  do not abort: the option is ignored with a hint to the administration, nothing lands in `.env`.
- **Reason:** After the first start the values apply only in the administration (entries of 11.12.), `settings.sh`
  rejects them. Lino's rule of 8.12.: what `setup.sh` sets, `settings.sh` must be able to change. Resolves the open
  clean-up version “remove setup options” there for these three.
- **Existing:** `config-registry.tsv` and the stacks pass the three variables through unchanged (takeover on
  update); an existing `.env` is not touched.
- **Reconciliation as a test:** `scripts/test-deploy-skripte.sh` requires for every option of both `setup.sh` that
  `settings.sh --list` lists the variable, or a named exception (run switches, `--tag`, first person).
  Exception without coverage: `--website-key-file` and `--turnstile-secret-file` (after setup the values are per
  newsletter in the administration; not part of this card).

## 2026-12-16 – Swarm smoke: default run only with mandatory values, special values in a second run (card 6FCA7229, deviation D2)

- **Decision:** `scripts/swarm-smoke.sh` first sets up only with `--public-url`, `--db-host` and `--db-password-file`
  (plus `--tag`, because otherwise the published version would run instead of the image under test); the first person is created
  as named by `setup.sh` with `admin.sh`. A second run in the same script (step 6b) sets up anew, with a
  different port, two replicas, website connection, backup command and `--admin-email`.
- **Reason:** With special values set, the default way was never run through as a whole (Lino's rule of 8.12.).
  One script instead of two: structure, throwaway Swarm and CI step exist only once.

## 2026-12-16 – Test helpers only with feature `testhilfen` (card 5FEFC819)

- **Decision:** `testdb`, `testgeraet`, `test_schluessel` and the approval without code (`approve_campaign`) are only
  built with `cfg(test)` or the feature `testhilfen`. The tests switch it on via the own dev-dependency;
  image and `cargo build` stay without it. `tests/auslieferung.rs` checks this. Unused things (`valid_email`,
  `subscribed_by_email`) are deleted.
- **Reason:** The delivered program should contain no ways that only tests use. Moving to `tests/`
  would not work, because the unit tests in `src/` need the helpers too.

## 2026-12-16 – Chosen customer after a new sign-in; „Erneut versuchen“ on load errors (card 6665C074)

- **Chosen customer:** After sign-in or setup in the same tab the remembered choice keeps applying if the person
  belongs to this customer; then the user interface fetches state and permissions anew for it (`angemeldet` in `api.svelte.ts`,
  the only way for all sign-ins). Signing out forgets the choice. Reason: the response to the sign-in always names the
  first customer; after an expired session one should continue working with the same customer.
- **Load errors:** One display (`Ladefehler.svelte`) with „Erneut versuchen“ for all pages; the button reloads only the
  affected part, filters and inputs stay. What does not exist (404) gets no button. If only the
  reloading of the running send or an action fails, the page stays. If the session cannot be queried,
  „Gerade nicht erreichbar“ is shown there instead of the sign-in page. No automatic repetition (only for the send, which
  reloads every 5 seconds anyway).

## 2026-12-16 – Rollback before customer separation blocked (card C7A6E12A)

- **Decision:** `update.sh --rollback` (Compose and Swarm) aborts if the target image does not separate customers, the
  running one does and the database has more than one customer or the number cannot be determined. No switch to
  override. Enforces technically “go back to it only as long as there is exactly one customer” (tenants stage 2).
- **Does the image separate?** Whether `mandant_mitglieder` is in the program (`docker create` and `docker cp`). Reason: also applies to
  already published images; a new label would have rated them all as “does not separate”, tags have no order.
- **Number of customers:** the line „Vor der Migration: N Kunden“ of `newsletter migrate` with the running image (Compose
  `run --rm`, Swarm the existing migration job). Reason: no new command (older images start the server on unknown
  commands), no second database access. The update probe holds the line against the real program.
  After restoring an older backup this query brings the database back to the running schema;
  the old image then runs with it as in the normal rollback.
- **Memberships:** Every `migrate` gives persons without a customer the membership of the first customer. Reason: the
  administration never removes the last membership, so only those from a rollback are without a row.
- **Not included:** The lock from the second newsletter (entry of 11.12.) still does not exist.

## 2026-12-16 – Common frame of the image scripts (card 87B30BD9)

Decision: Start, services, clean-up and image checklist are in `scripts/dienste.sh`; Mailpit, passkey,
appearance and screenshot in `scripts/browser-hilfen.mjs` (previously `mail-ja.mjs`, also used by the E2E tests).
`make bilder-icon` and its scripts are removed (card 385C011C done).
Reason: One place instead of copies per script; no second helper file.

## 2026-12-16 – Test setup in one place (card 9E9598C9)

- **Decision:** The setup of the application for the HTTP tests exists only in `tests/gemeinsam/aufbau.rs` (`options`,
  `datenbank`, `rp`, mails in memory); deviations via `Options { feld, ..options(…) }`. The Turnstile dummy is
  in `tests/gemeinsam/turnstile.rs` (also for E2E). Only what really behaves differently stays own (tenants:
  remembers the sender, Turnstile always passes). `test_eingabe`, `fuer_test` and `mit_aufloeser` belong to the
  test helpers, `gruppe_rechte_setzen` is deleted (`gruppe_setzen`).
- **Reason:** Every new field in `Options` meant changing five places.

## 2026-12-16 – Links to privacy and legal notice per customer (card 92CD8770)

- **Decision:** Two optional addresses per customer (`mandanten.datenschutz_url`, `impressum_url`, migration
  `0026`), maintained under „Einstellungen“ at the sign-up page, delivered via `/api/einstellungen`. Only complete
  addresses with `https://` or `http://`. The links are below every public page of the customer (sign-up,
  confirmation, unsubscribe, error pages) and open in a new tab. Without an entry nothing is there, also for the
  first customer there is no preset from the environment.
- **Reason:** The sign-up page collects addresses; the legal notice must be reachable from every page. Per customer, because
  the controller is the customer, not the individual newsletter. The mail footer stays unchanged.

## 2026-12-16 – Sign-in errors and cookies in one place (card 6187D96D)

- **Decision:** `Anmeldefehler::antwort` in `src/verwaltung.rs` is the only mapping to status and text,
  for the administration and the assistant's sign-in page. A lock reads there „… bis HH:MM Uhr gesperrt.“
  (German time, rounded up to the full minute), also for the assistant's passkey, which so far only said „hat nicht
  geklappt“. The administration's user interface still builds its more detailed message (account or connection)
  itself from `gesperrt_bis` and `konto`.
- **Decision:** Cookies are only read by `cookie_werte`, set and deleted only via `cookie`; deleting the
  session thereby also carries `Secure` under https.
- **Reason:** Text and cookie attributes existed twice and drifted apart.

## 2026-12-16 – One backup way and operating scripts like the template (card 1EC18CA9)

- **Decision:** Backup and restore exist only in `scripts/backup-db.sh` and `restore-db.sh` (access in
  `db-common.sh`: Swarm by one-off service on the external MariaDB, Compose in the `db` container); `deploy/compose/backup.sh`
  and `restore.sh` only call them. `update.sh` uses them to back up before every update, except on first installation;
  `NEWSLETTER_BACKUP_COMMAND` replaces that. The rollout is in `scripts/swarm-deploy.sh` (only sourced, no
  second entry point), placement, secrets and change list in `placement.sh`, `secrets.sh`, `changes.sh`,
  settings of the rollout in `config-extra.tsv`.
- **Reason:** Lino (8.12.): Todolino is the model, everything from it must be in. Without built-in backup the
  protection before an update depended on a command that every operator had to write themselves.
- **Deliberately different from the template:** no `bootstrap_token` (first person via `admin.sh`), no config with
  check script (`newsletter healthcheck`), `database_url` only for the rollback path.

## 2026-12-16 – Recipient list on the phone, „Eingetragen am“ instead of „Angemeldet“ (card 6D29DD73)

- **Decision:** In the narrow view the address is alone in the first line and wraps if needed;
  status, origin and date are below. Search field and status selection are both 40 px high.
- **Decision:** The date from `signup_at` is called „Eingetragen am“ in the list and single view, the first entry in the
  history „Eingetragen (Herkunft: …)“. The column names of the downloaded table (`angemeldet_am`) stay.
- **Reason:** The address is the most important detail and was cut off. For unconfirmed recipients the date is
  the day of entry; nobody unconfirmed should appear as „angemeldet“.

## 2026-12-17 – `.env` names only rolled-out versions (card E2AC4AAC)

- **Decision:** `update.sh` gives docker the new tag via the environment and writes `NEWSLETTER_IMAGE_TAG` and
  `…_PREVIOUS` only after success. Swarm: when all services are ready. Compose: when `up -d` has succeeded, even if
  the container does not become ready afterwards (it is running after all; so `--rollback` leads to the predecessor).
- **Reason:** Before, after an abort the new tag was already in `.env`, the next update reported „schon aktuell“
  and `--rollback` pointed to the wrong version. If `update.sh` is aborted while waiting in Swarm, the
  old tag stays; the same command brings `.env` and Swarm together again.

## 2026-12-17 – `.env` values only via `env_wert`, `admin.sh` needs the `.env` (card 74615383)

- **Decision:** Scripts read individual values with `env_wert` from `deploy/swarm/lib.sh`; the last entry applies.
  The MariaDB version of the client is there as `DB_CLIENT_IMAGE`. `deploy/swarm/admin.sh` aborts without `.env` with
  a message instead of assuming the stack name `newsletter`.
- **Reason:** Every script read the file differently (`admin.sh` took the first entry and ended silently without a file). A
  guessed stack name could hit the wrong one on a manager with several stacks.

## 2026-12-17 – `newsletter.bearbeiten` and `newsletter.verwalten` before stage D (card 90E4E155)

- **Decision:** The two permissions are built (replaces “only come with stage D” of 11.12.; follow-up card from the brain).
  So that neither leads into nothing, they secure what already works today: `newsletter.bearbeiten` the name (per
  newsletter), `newsletter.verwalten` the identifier (whole customer). Both via the administration interface and the
  tool `newsletter_aendern` (`newsletter::aendern`); stage D builds its page on it.
- **Reason:** Creating and archiving need the rollback lock of stage D, texts and check addresses the program still reads
  from the customer. Building ways for that now would be a second solution.
- **Decision:** The assistant additionally needs `assistent.versenden` (for the name, for the same newsletter).
  Name and identifier are unique within the customer, also against each other.
- **Reason:** It finds newsletters by name or identifier.
- **Decision:** „Verwaltung“ gets both permissions, „Adresspflege“ `newsletter.bearbeiten` (concept section 5),
  also for newly created customers.

## 2026-12-17 – Tags and pre-registration form (card 1214D1B3, concept `docs/konzept-interessentenliste.md`)

Decision (author of the concept, check by a third agent still pending): Pre-registering sets only a tag,
never a newsletter subscription. New addresses get the status `ohne` and only come into being on confirmation; open requests
and proof of consent are in `tag_anmeldungen`. Tags apply per customer, website and MCP name the
unchangeable identifier. No new permissions. Sending to a tag: see next entry.
Reason: own consent per purpose; existing sign-ups stay untouched; rollback to the previous image stays possible.

## 2026-12-17 – Pre-registered people get an own mail, not the main newsletter (Lino 21:10, card 1214D1B3)

Decision (Lino): When the shop opens, a second, own mail goes to the interested people. Implementation as
a send to a tag (concept section 11); built by 18.12. 09:00 only if time remains, otherwise follow-up card.
Reason: Most interested people get the main newsletter anyway; whoever is only pre-registered has only consented
to that.

## 2026-12-17 – Pre-registering only via the PHP SDK, texts from the caller (Lino 21:12, card 1214D1B3)

Decision (Lino): No own form page in the newsletter system, only interface and SDK method. The
wording comes later from the website; version (mandatory) and wording (optional) are logged. The
confirmation mail has only neutral placeholders adjustable per tag. Takes precedence over the earlier entries of this day.
The targets of the mail links (confirm, opt out) stay in the newsletter system.

## 2026-12-17 – Rework for acceptance of the concept (card 1214D1B3)

- A tag set by hand does not prevent the confirmation mail; only one's own click creates the proof.
- MCP can also create, rename and delete tags (`tag_speichern`, `tag_loeschen`). Reason: assistant and
  administration can do the same. Replaces “only read and set”.
- Own page „Tags“ instead of a window in „Empfänger“. Reason: visible entry point, room for mail text and states.

## 2026-12-17 – Concept mockups aligned with the real app (card 1214D1B3, acceptance f-4d757765)

- **Decision:** The sketches replicate the bar (symbols, customer logo, drafts, person and sign-out) and the
  recipient table (column origin, „Eingetragen am“) after `Shell.svelte`, `navigation.ts` and `Empfaenger.svelte`.
  „Tags“ is in the group Newsletter below „Empfänger“ with the symbol “tag”, only one new column „Tags“.
- **Decision:** The status label is written in lower case „kein newsletter“ like „angemeldet“; the invalid
  opt-out link has its own sentence. Reason: consistency with `Status.svelte`, the sentence „auf der Website noch einmal
  eintragen“ does not fit there.

## 2026-12-17 – Implementation of the list of interested people, server (card 1214D1B3)

Decisions while building where the concept specified nothing:

- `/api/website/anmelden` rejects a request with `tag` (400). Reason: a mixed-up address should sign nobody
  up for the newsletter who only wanted to pre-register.
- „Abmelden“ by the administration does not exist for „kein newsletter“ (409). Reason: there is nothing to unsubscribe, and
  „abgemeldet“ would be a false proof.
- The assistant's tools need its permission **and** the administration's permission (intersection). Reason: via the
  chat never more goes than in the user interface.
- Opting out before confirming discards the open request. Reason: the second link of the same mail must always work.

## 2026-12-17 – User interface for tags: only display and operation, no own texts for readers (card C9CA7EA2)

- **Decision:** The pages `/vormerkung/…` are a button without a form in `frontend/src/App.svelte` (as with the
  newsletter). Recipients with status `ohne` have in the administration neither „Adresse ändern“ nor „Empfänger abmelden“,
  and instead of the empty newsletter proofs there is the reference to „Vormerkungen“.
- **Reason:** Both buttons could only fail with `ohne` (no subscription; the server rejects changing). Consent and
  form texts belong to the website (Lino 17.12.).
- **Addition:** `GET /api/interesse/bestaetigen` and `…/abmelden` additionally name the tag name (`tag`). Reason: the
  accepted mockup shows it; without it the person does not know what they are confirming or what they are opting out of.

## 2026-12-18 – Secrets in deploy: key change, generated keys, release channel (cards 661F1EA8, 76AD2CF7)

- **Decision:** `settings.sh --rotate NEWSLETTER_ENCRYPTION_KEY` creates a new secret, remembers the previous one in
  `ENCRYPTION_KEY_OLD_SECRET` and leaves re-encrypting to the existing start of the program; `update.sh` empties
  the entry as soon as the app is ready. Website key, Turnstile and SMTP are still changed only in the administration.
- **Reason:** Before, a new key made all mail server passwords unreadable, the right way was manual work with
  `docker secret create` and `stack rm`. A second way for values of the administration would be a duplicate solution.
- **Decision:** Self-generated keys are once in `schluessel-sichern.txt` (0600) next to the `.env`.
- **Reason:** A Swarm secret cannot be read; without a copy there is no backup and no website connection.
- **Decision:** `NEWSLETTER_RELEASE_KANAL` is in the template as `stable` (new installations), without a line
  `rolling` applies (existing). Scripts for the release via tags `deploy-<Version>` from `deploy-branch.yml`; `image.yml` no longer moves
  `latest` on release tags.
- **Reason:** Lino (14.12.): channel selectable; the branch `deploy` follows main, but the scripts must match the release.
- **Reconciliation with 6F928B30:** The change to the same start files (`.env.example`, `config-registry.tsv`,
  `settings.sh`, `setup.sh`) builds on the completed .env rebuild. The template still contains the twelve
  start and special values. Among them are address, database connection and secret names. Contents, sender,
  website access, Turnstile and assistant release stay in the administration. Older values stay readable for the one-time
  takeover and the rollback path. The test and dry-run settings do not change the template for new installations.
- **Reconciliation with the Todolino template 7F49288E:** Newsletter takes over the flow with masked input,
  secret inventory, lock, check and controlled rollout. The files are adapted to Newsletter:
  `setup.sh` assigns the name of the database secret automatically and leaves SMTP to the administration.
  `settings.sh` also supports the rotation of the encryption key for stored mail server passwords.
  `update.sh`, `lib.sh`, `lock.sh`, `placement.sh`, `changes.sh` and `healthcheck.sh` use the
  Newsletter stack with own migration job, release channel, rollback path and optional preferred node.
  Stack files and start variables follow the Newsletter configuration.
- **Decision:** A change of the database destination checks and migrates the new destination. With the same destination a
  change of the credentials only checks the login from the Swarm network. So the password can also be changed after a
  rollback when the database already knows newer migrations. The running service is only rolled out after
  a successful check.
- **Decision:** The name of the new database secret contains a timestamp. The output names the old
  secret for cleaning up as soon as no service and no rollback needs it any more. Unlike
  the Todolino template, Newsletter does not delete it automatically. An aborted change, a Swarm rollback or
  a service sharing it may still need it.

## 2026-12-18 – Import and „Empfänger hinzufügen“ act only on the chosen newsletter (card BF7B5858)

- **Decision:** `importieren` gets the chosen newsletter (`Optionen.ziel`). Persons without a subscription in it count as “foreign”
  and stay untouched, also for persons with permission on all newsletters; new addresses get their subscription only in the chosen
  newsletter (`newsletter::abo_anlegen`). „Empfänger hinzufügen“ does the same and names no ID for persons of other
  newsletters. The command line (`ziel: None`) stays customer-wide.
- **Decision:** `schluessel_wechseln` takes `newsletters.website_schluessel` and `newsletters.turnstile_secret` along; the
  columns have existed since migration 0021, so they do not arise only later.
- **Reason:** Before stage D the person's scope sufficed; with “all newsletters” an import for newsletter 1 would have signed
  persons of newsletter 2 up or off. A key change with subsequent removal of the old key would have made the columns
  unreadable.
- **Open (stage C/D):** Status changes of existing persons are still on `contacts`; subscription states separate per newsletter
  are only maintained by the stage that creates subscriptions in a second newsletter.

## 2026-12-18 – Delivery analysis: read bounces, one page „Zustellung“ (card FBE7AD78)

- **Decision:** The delivery analysis reads bounces (delivery reports) from the sender mailbox, read-only
  (way: see 20.12. “IMAP first”).
  Replaces “bounces not included” from `konzept/mandanten.md` and `konzept/mehrfach-newsletter.md`. It shares the page
  „Zustellung“ with the deliverability check (B4361309). No open or click tracking. Concept:
  `konzept/zustellung.md`.
- **Reason:** `sent` only means “accepted by the outbox”; why mails did not arrive is presumably mostly only in the bounce (assumption, is clarified before package 2a).

## 2026-12-18 – Setup overview and sender hints (card 498B4CF0)

- **Decision:** `healthcheck.sh` leads through the checks on the server. In the administration „Noch offen“ shows the
  tasks the signed-in person can do. A test mail counts as soon as the default mail server has accepted it.
- **Decision:** „Mailserver“ names SPF, DKIM and DMARC and explains the check in the test mail. The automatic
  check comes with B4361309 onto the page „Zustellung“ (coordination with the brain on 18.12.).
- **Reason:** The setup overview can only recognise acceptance by the mail server. For the automatic
  check results there is one common place.

## 2026-12-16 – Hardening: one place per rule (card D3B24607)

- **Decision:** Inputs from public forms are cleaned in one place (`clean_source`), CSV quoting
  in one (`csv_feld`), throttle keys in one (`limit_key`, also for the assistant sign-in), disconnecting connected
  assistants in one (`anmeldung::assistenten_trennen`, also on blocking). An incomprehensible answer of the outbox counts
  as final and is not repeated, as the report says.
- **Reason:** Duplicate rules drifted apart; every rule now has a test.

## 2026-12-18 – Accepted proposals from the maintenance reviews (card 94EE8AE8)

- **Decision (Lino, reviews 066B072B, D2B3C896, AF6DDD74):** The state `cleaned` is called for humans „dauerhaft
  ausgeschlossen“ (overview, recipient list, import report, messages, assistant); in database, filter parameters,
  CLI and Mailchimp import it stays `cleaned` or `bereinigt`. „Versände“ shows „gescheitert“ only from 1 and thereby replaces
  the rule of 14.12.; with a paused send it says „noch N offen“ (waiting or currently being sent).
- **Decision:** „Noch kein Newsletter verschickt“ with „Ersten Entwurf schreiben“ is only shown as long as there is neither a
  send nor a draft (otherwise as before the hint to „Entwürfe“). The zeros are only grey as long as there are
  no recipients at all. **Reason:** „Ersten Entwurf“ would be wrong next to an existing draft.
- **Decision:** The preview shows „Text“ without an own choice as long as there is no HTML version, otherwise „HTML“.
  „Erneut senden“ is a link in the ticked line of step 1.

## 2026-12-18 – Confirmation mail can be switched off per sign-up form (Lino, HITL 18.12., card 07198739)

- **Decision (Lino):** Can be switched off per form (newsletter sign-up, pre-registering per tag), default on. Changes for
  switched-off forms “every sign-up gets its own confirmation mail” (10.12.) and the double opt-in on
  pre-registering (17.12.).
- **Implementation:** Switch on the default newsletter (= sign-up page and website form) and per tag, in „Einstellungen“
  or in the tag dialog; in chat via the existing tools `newsletter_aendern` and `tag_speichern`. No new
  permissions. Migration `0029` only adds columns with a default.
- **Proof:** Time, IP, source, version and wording as before; `confirmed_at` stays empty and
  `ohne_bestaetigung` marks the entry. If the mail is switched on again, such entries do not count as
  confirmed. No welcome mail. Import and „Empfänger hinzufügen“ unchanged.
- **Exception:** Whoever has unsubscribed (newsletter) or opted out (tag) before still gets the
  confirmation mail; reason: otherwise anyone with someone else's address could undo their unsubscription. `sofort` in the
  response depends only on the form, never on the address.

## 2026-12-18 – Second opt-in way per customer: „Formulare“ on the list of interested people (card B21060E7)

- **Decision:** An opt-in way (user interface: „Formular“) belongs to a customer and has name, tag and optionally
  Turnstile (with site key; the secret stays the customer's). The entry runs through the same pre-registration
  as the PHP library (`store_interest`, `tag_anmeldungen`, double opt-in, mail links): no second way to the tag.
  Source is the name of the form, version `weg-<kennung>`, wording the text next to the checkbox.
- **Decision after acceptance:** Every form decides itself whether it sends the confirmation mail.
  Two forms may set the same tag and differ on sending. Old forms inherit once the
  previous choice of their tag and stay released. Subject and text are still maintained on the customer's tag.
  The form dialog opens exactly this editor. **Reason:** The release and the mail switch concern the
  sign-up way, the text concerns the common purpose of the tag.
- **Decision:** The code snippet sends directly from the browser (`text/plain`, no CORS preflight,
  `Access-Control-Allow-Origin: *`, no cookies) to `POST /api/ways/<kennung>`. Reader IP from the connection,
  throttle and hidden field as on the sign-up page. Supplements the entry of 17.12. “Pre-registering only via the
  PHP SDK”: websites without PHP need the code (Lino, card B21060E7); the SDK stays for server connections.
- **Decision:** Permissions as with tags (`kontakte.lesen` view, `newsletter.verwalten` change); MCP names English
  (`optin_ways`, `optin_way_save`, `optin_way_delete`), table `optin_ways` (migration 0030, additions only).

- **Decision after acceptance:** The connection is chosen on creation. „Eigene Domain“ delivers an
  HTML snippet for the page content. „PHP-SDK“ delivers a PHP file that signs via the existing website key.
  Both connections set only the tag via the same pre-registration. The PHP way binds the form ID into the
  signature and is limited to the key's customer.
- **Decision after acceptance:** New forms in the test only accept one fixed own address. The
  successful test is a real tag entry, with mail switched on only after the click on the confirmation link.
  After that the form can be released for everyone. The embedded code stays the same. **Reason:** So
  the customer can check the website and the actual confirmation before visitors can sign up.

## 2026-12-18 – Address in e-mails: default per customer, override per form, way B first (card 9BE7E000)

- **Decision (Lino):** Per customer one default address with a choice of DNS (way B, own subaddress) or SDK (way A,
  follows); the address of the newsletter system stays selectable without a warning and is the preset. Existing customers
  send after the update as before. Every form can have its own address for its confirmation link;
  unsubscribe links (footer, `List-Unsubscribe`, welcome mail, opting out) always run via the customer default. The
  changeable path `/k/…` comes later; the hosts are in their own table and do not preclude it.
- **Implementation:** `Mandant::basis` is the one place for all reader links, `Mandant::confirm_basis` additionally takes the address
  of the form. A middleware before routing assigns hosts (`src/host_routing.rs`); on a customer address
  only its public pages, tokens of other customers count as invalid there, unknown hosts 404 as soon as an
  address is entered. Photos in the newsletter are rewritten to the customer address on sending (question 3),
  mails to administrators keep the system address (question 4, passkeys).
- **Decision:** Changing (default and form) only in the administration with permission `kunde.verwalten` and
  passkey confirmation, like website key and mail server. The assistant names the addresses (`kunden`) and checks them
  (`customer_link_check`). The tool names the customer via `customer` and on existing calls still accepts
  `kunde`. **Reason:** A new address binds a foreign host to the customer.
- **Decision:** The check calls the subaddress via https without redirect (destination not in the private network,
  as with the mail server) and expects an HMAC response with the installation key. The superadmin takeover without a
  passed check from the concept is not built.
- **Replaces:** “The targets of the mail links stay in the newsletter system” (17.12.) and “path instead of own address” (7.12.).
- **Way A (addendum, same day):** Page on the website via the PHP SDK (`Newsletter\LinkPage`, example
  `sdk/php/examples/newsletter.php`). Links in mails then `…/newsletter.php?action=…&token=…` (one place:
  `links.rs`). The page asks signed `POST /api/website/link` (only check on opening, execute only by button
  or one-click POST); the token must belong to the key's customer. „Prüfen und speichern“ calls
  `?action=check&c=…` and expects an HMAC response with the website key. „Schlüsseldatei erzeugen“ stores
  the key encrypted and outputs it once as a file; replace only after an explicit yes. **Still open:**
  photos via the page (stay on the system address with way A), package download from the administration.

## 2026-12-19 – Form dialog: address and embedding separated, both selectable per form (cards 9BE7E000, 77339CAF)

- **Decision (Lino on E9A596BD):** Per form both can be chosen, own domain (DNS) and page on the
  website (SDK). The field „Adresse für Bestätigungen“ is directly in the dialog on creating and editing; the
  preselection is „Standard des Kunden (Adresse, Weg)“, without a set default the address of the newsletter system (without
  a warning). The embedding (HTML code or PHP library, value `domain` or `php` in API and MCP) is separately called
  „Einbau auf Ihrer Website“ in the dialog. There is no second address choice on editing.
- **Implementation:** `optin_ways.link_page` (migration 0034) next to `link_host`, both exclude each other;
  `POST /verwaltung/api/ways/{id}/link-address` takes `mode` (`default`, `subdomain`, `website`). On creating, the
  form is saved first and then the address set; if that fails, the form stays and the dialog jumps
  into editing with the message. `GET /verwaltung/api/link-address` delivers the customer's default (permission
  `kontakte.lesen`) for the first choice.
- **Way A, addendum to 18.12.:** Photos run via the page (`?action=photo&id=<Token>` →
  `POST /api/website/photo`, only photos of the key's customer); `rewrite_photo_links` is the one place for the
  rewriting. The files for the website come as a ZIP from the administration (`GET /verwaltung/api/website-files`,
  from `sdk/php` in the image). The interface `/api/website/link` and the PHP SDK of way A have English names
  (`reader_ip`, `result` with `valid|confirmed|unsubscribed|removed|invalid|expired`, `ConfigurationException`,
  `RejectedException`); links in mails already sent stay valid, an already embedded `newsletter.php` must be
  downloaded again. **Reason:** “Code only English” (18.12.); v0.11.0 is only one day old.
- **Still German then:** the rest of the PHP SDK, the fields of `/api/website/anmelden|interesse` and `fehler` of the
  address API; converted with the addendum below (“Website way completely English”).

## 2026-12-18 – Sending to a tag (card 03B32A13)

- **Decision:** No second newsletter with own subscriptions, but the same send with recipient circle “tag”
  (`campaigns.tag_id`, migration 0033, additions only). Draft, test mail, approval, throttling and report stay.
- **Recipients:** Tag on the address **and** own, not withdrawn entry, not permanently excluded;
  the newsletter subscription does not matter (own consent). Tags set by hand get nothing; the number is
  named. Entries without a confirmation mail count: the switch “without mail” means “applies immediately”.
- **Safety:** Opting out (link, one-click) also takes effect between approval and send. A deleted tag leaves the
  draft without recipients (no foreign key), it never falls back to all subscribers. A different recipient circle
  needs a new test mail.
- **Permissions:** Tags belong to the whole customer, therefore only with the respective permission for all newsletters.
- **Groups** (BD23868F) are not part of it.

## 2026-12-19 – Website way completely English, address per form also via MCP (card 77339CAF, acceptance of v0.11.1)

- **Names (assignment: without exception):** PHP SDK `Client::subscribe|preregister`, `Key`, `ReaderIp`, `Signature`, `Result`,
  `Transport::send`; ways `/api/website/subscribe|preregister`; headers `X-Newsletter-Time|Signature`; responses
  `result`, `error`, `field`, `immediate` with English codes; the address API (`link-address`, `website-files`)
  answers with `error`/`field`. Texts for readers stay German.
- **Old names only where an embedded way still sends them:** an already copied library (0.11.1 and older)
  uses `anmelden`/`interesse`, the old field names and `X-Newsletter-Zeit`. Recognised by this header, it gets
  the old responses. Translation happens in one place (`english_wire_names`). There are no PHP aliases for the old class
  names: page and library are downloaded together. The rest of the administration API stays with `fehler`.
- **Address per form via MCP:** read with `optin_ways`, set with `optin_way_link_address`; the same check as in
  the administration (`link_address::Checker`). Permission as there (`kunde.verwalten`) and `assistent.versenden`. The
  administration's passkey prompt does not exist in MCP; the step is protected by the check of the address.
- **Naming:** Both ways are called „Eigene Domain (DNS)“ and „Über Ihre Website (SDK)“ everywhere; errors are at the field.

## 2026-12-19 – Mandatory values at startup (card 3797971C)

- **Decision:** For starting only the database, `NEWSLETTER_ENCRYPTION_KEY` and `NEWSLETTER_PUBLIC_URL` are needed
  (no fallback value `localhost` any more). `SMTP_*` is not mandatory: mail servers are maintained in the administration.
- **Reason:** Without a public address the program looked healthy, but the links in the mails pointed to the server
  itself. The start of the built image per architecture is still checked by `scripts/smoke.sh` in `image.yml`.

## 2026-12-19 – One confirmation way for sensitive changes (card 043A3814)

- **Decision:** Installation switches („Server“) as well as creating and renaming customers require, like all sensitive
  changes, `bestaetigt!` (passkey or password, 5 minutes). The body field `bestaetigt` and the `confirm()` prompt
  are dropped. The route `gruppen/{id}/newsletter` is removed: permissions and newsletter selection are saved only by
  `gruppen/{id}/rechte`, also on creation in one transaction (`create_group_with_scope`).
- **Reason:** A taken-over superadmin session sufficed for security-relevant switches; two ways or two
  requests allowed intermediate states with broader permissions.

## 2026-12-19 – One rule, one place: unsubscribing, origin, import time zone, images (card B30C77D5)

- **Decision:** Unsubscribing happens only in the store (`mark_unsubscribed`), the check “JSON and own origin” is in
  `web::check_json_from_origin`, the import time zone is everywhere `import::DEFAULT_TIMEZONE` (Europe/Berlin), the
  image rule is `fotos::images_allowed` and applies on saving via assistant, administration and command line. Hex only from
  `hilfe.rs`.
- **Reason:** The copies had drifted apart (an open request stayed after unsubscribing by link, consent times differing by
  1–2 hours, images without `https://` got through). Environment variables bypassing `config.rs` stay
  as “later” as in the findings list.

## 2026-12-19 – Deliverability: domain check on „Zustellung“, spam estimate on the draft (card B4361309, concept)

- **Decision (accepted on 19.12. without remarks, is built as recommended):** Per mail server SPF, DKIM, DMARC, reverse resolution,
  block lists and MX on the page „Zustellung“ (sending address from the check mail; block lists with counter-check, error answers
  count as “not checked”; only SpamCop is proposed, Spamhaus free only non-commercial); the
  explanation box on „Mailserver“ moves there. DKIM via a check mail to the own sender address, fetched with
  the retrieval of the delivery analysis. Spam estimate from own rules on the draft, only warns. No third-party
  checking service, no `rspamd` (queries third-party lists in the default setting). Concept: `konzept/zustellbarkeit.md`.
- **Reason:** Contents stay in-house, and every check exists in exactly one place.

## 2026-12-19 – Spam estimate built (card B4361309, package B)

- **One place:** The rules are only in `src/spam_check.rs`; administration (`…/spam-check`) and assistant
  (`check_draft`, `test_mail_senden`) show the same result. Nothing is stored or looked up.
- **Own request instead of part of the draft data:** So the box can show “is being checked” and “did not work”
  without blocking test mail and approval.
- **HTML read ourselves:** A small reader for links, images and visible text, no further library.
- **Thresholds:** Subject over 90 characters; capital letters from 8 letters; “almost only images” under 200 characters of text.
- **Not included:** The hint about open points of the domain check only comes with package A; before that there would be nothing
  it could refer to.

## 2026-12-19 – Sending to several tags, “and” or “or” (card 03B32A13, remark Lino 19.12.)

Supplements “Sending to a tag”; it stays one way.

- **Selection:** Draft, preview, assistant and MCP name a list of tags (`tags`, empty = all subscribers) and with
  several `tag_match` `any` (or) or `all` (and). Without the word nothing is saved, nothing is guessed; in
  the user interface “or” is preselected and immediately visible with the number. The earlier MCP field `tag` is rejected
  with a hint, so that an assistant does not send to everyone unnoticed. There are no mixed expressions (and + or).
- **Storage:** `campaigns.tag_id` stays the switch (empty = subscribers, number = this tag, 0 = list in
  `campaign_tags`), migration 0035 additive only. Existing drafts and their test mails stay valid; an older
  image after a rollback reads 0 as a deleted tag and sends to nobody.
- **Recipients:** “or” = at least one chosen tag with own entry, “and” = every one. Every person gets one
  mail. A deleted tag never counts; with “and” the draft then reaches nobody.
- **Unsubscribe link rule with several tags:** A click on „Austragen“ (footer and one-click) removes **the tags of this
  mail for which the person registered themselves**, and withdraws the entries for them. Tags set by hand,
  the newsletter subscription and other tags stay. For this the link names entry and send (`token.Versand`); the
  page names exactly the tags the click removes (one function for both). If the tag of the entry is deleted,
  the withdrawal is still recorded. Edge case: if the person
  registered a tag of the mail themselves earlier and withdrew it and the administration sets it anew by hand, the page
  names it too and the click removes it (page and click stay the same). The footer only names the tags
  for which the person registered themselves. **Reason:** Otherwise after „Austragen“ the same kind of mail would come again
  via the second tag; a tag without own entry never triggers a mail, deleting it silently would only take data away from the
  administration (acceptance 19.12.); a selection page per tag would be a second unsubscribe way.

## 2026-12-19 – The assistant checks the address like the administration (card C036A452)

- **Decision:** `customer_link_check` checks the stored address via `Checker::saved` (`src/link_address.rs`),
  which according to `link_mode` calls the same checks as saving in the administration. No own check in MCP.
  **Reason:** The second check treated the website page as a domain and reported a DNS error that did not exist.

## 2026-12-16 – Several newsletters, stage C: public ways per newsletter (card CD5DB3F6)

- **Source:** Sign-up, confirmation and unsubscribing work on `abos` (`src/abos.rs`); `contacts` mirrors the person
  in the same transaction: signed up as soon as one subscription is signed up, otherwise cleaned, otherwise unsubscribed before waiting.
  With exactly one newsletter the mirror is one to one; import and administration keep writing `contacts` there, and
  `newsletter migrate` only reconciles these customers. Reason: no second version of the sign-up, the rollback stays possible until the
  second newsletter, and an unsubscription at one of several newsletters survives every update.
- **Names and texts:** With only one newsletter mails, pages and texts stay as before (the customer's texts; „Newsletter 1“
  appears nowhere), except for the word for the unsubscribe way (next point). From two on mails and pages name the
  newsletter; its own texts and its sender apply, empty fields come from the customer.
- **One word for the unsubscribe way:** everywhere „abmelden“ (mail footer, subject, page, button, result), not alongside it
  „abbestellen“; so it is in concept and design 15. Applies also with only one newsletter.
- **Consent:** In the selection the checkbox per newsletter is the consent, nothing is ticked in advance (except the
  newsletter whose page `/anmelden/<kennung>` one opens). Limit for confirmation mails per person and newsletter.
- **Without a value** (older callers, website without `newsletter`): the only public one, otherwise the default.
- **Administration „Abmelden“:** only the subscriptions of the permitted newsletters; whoever may all, unsubscribes the person completely (card 339BEF4F).
- **Not yet (stage D):** colour and logo per newsletter, website key and Turnstile per newsletter, own
  mail server per newsletter. Import and „Empfänger hinzufügen“ create the subscription for new persons in the
  chosen newsletter (card BF7B5858); if the import changes the state of a known person, with several
  newsletters that is still on `contacts`. Stage D must move this into the subscriptions before creating a second newsletter.
- **Together with pre-registration (status `ohne`):** An `ohne` subscription is no subscription: unsubscribing does not change it, and in
  mirroring any other subscription counts more. The sign-up gives a pre-registered person their unsubscribe link.
- **Tags (cards BD23868F, 1214D1B3):** Tags hang on the person and change no subscription; the assignment person ↔ newsletter
  stays encapsulated in `src/abos.rs`.
## 2026-12-19 – Stage C merged with the state of main (card CD5DB3F6)

- **Without a confirmation mail** (form setting from `main`) runs over the same sign-up way per subscription (`signup_abos`),
  not over a second one. Reason: one rule in one place; whoever is unsubscribed at a newsletter also only comes back
  there by click.
- **Unsubscribing** has one place: `unsubscribe_abos` (`src/abos.rs`), for public ways and administration. Replaces the
  rule from B30C77D5 on `contacts`, which is now only the mirror.
- **Customer addresses:** `/anmelden/<kennung>` and the links of every subscription apply there too.
- **Still open for stage D** (before creating a second newsletter): On the page on the customer's website
  (address in mails, way A) after unsubscribing the offer “unsubscribe from all” is missing, and it does not name the
  newsletter; “confirmation mail off” applies per customer (setting of the default newsletter).
- **Names:** The German names from stage C written before the rule “Code only English” are taken over unchanged;
  new things are English. Renaming belongs to the ongoing conversion of the legacy code.

## 2026-12-18 – Assign persons across all customers (card 8466046A)

**Decision:** One page per person (superadmins only, independent of the chosen customer) shows all customers with
groups. Removing the last customer blocks access; membership and groups stay. Whoever newly gets
access receives the notice as when connecting an account (ADR of 7.12.), none without a mail server there or if
blocked. Further details per person belong on the same page.

**Reason:** Every person needs at least one customer; without it they would be assigned to the first one again at the next
start. With the block, „Entsperren“ restores the old state, an own state “without customer” is not needed.

## 2026-12-19 – Assign to another customer: build without review (card 8466046A)

Lino 19.12. 22:14: the feature without concept review, with automatic acceptance. Build concept:
`docs/konzept/assign.md`. Replaces the open assignment questions 1–7 from the entry on the life cycle.

- **One way:** „Anderem Kunden zuweisen“ on the object, one dialog with preview; via MCP `customer_assign`. **Reason:**
  no second page and no second button for the same thing.
- **Permission:** only whoever administers all customers. **Reason:** the action reaches across the boundary of two customers.
- **Recipients and tags** only with the checkbox „Einwilligung gilt beim neuen Kunden“. **Reason:** the system cannot check it.
- **Same address** is merged, unsubscribed stays unsubscribed, both proofs stay.
- **Assigning a newsletter** merges into the existing newsletter of the destination. **Reason:** today one per customer.
- **Old sends:** numbers without an address stay with the old customer.
- **Assigning a form:** the website with the old key is accepted for another 30 days. **Reason:** no
  sign-up is lost.

## 2026-12-19 – Assigning: addenda after acceptance f-4a9d15a3 (card 8466046A)

- **The person's page** belongs to the build (no longer open question 8); only there is the button, one block per customer.
- **Removing the last customer** blocks; the blocked page shows only reason, „Entsperren“ and the stored assignment.
- **No „Rückgängig“ button;** what reassigning back does not restore is in bold in the dialog.
- **Old links** via a link group per customer (`mandanten.link_group`) and `former_link_tokens` for entries dissolved when
  merging. **Reason:** pairs of two customers break as soon as something moves across three customers.
- **Whoever administers all customers** is not blocked when the last customer is removed (needs no assignment).
- **A tag that a draft selects** is not assignable; a draft with a tag missing at the destination likewise. **Reason:** without
  a selection the draft would go to everyone.
- **Words:** person, „gehört zu“, sign-in (password, passkeys), preview.

## 2026-12-21 – Draft view after acceptance: header, invalid test mail, images (card 75584588)

- **Decision:** The header of the draft view names the save state once. Who saved last is in
  „Gespeichert … von …“; next to it only the link „Im Protokoll ansehen“ stays (`ObjectHistory` with `linkOnly`). Without
  the permission to edit (no save state) „Zuletzt geändert von …“ stays.
- **Decision:** If someone changes the draft after a test mail, the bar jumps back to „Test-Mail“ and a
  sentence says why: „Sie haben den Entwurf nach der Test-Mail geändert. Der bisherige Code gilt nicht mehr: Schicken
  Sie sich eine neue Test-Mail.“ The sentence applies only in the session in which it was changed, not after reloading.
- **Decision:** The footnote of the preview („Die Test-Mail vor der Freigabe bleibt Pflicht“) is not shown to
  persons who may neither test nor approve.
- **Decision:** There is no full screen on the phone (there the tab „Vorschau“ is the large view), so there
  is no phone image for it either.
- **Reason:** Findings M1, M2, N1 and N3 of the acceptance of build 2.

## 2026-12-20 – Assigning: decisions during the build (card 8466046A)

- **Confirmation:** Every assignment requires passkey or password like other sensitive changes; the preview does not.
  **Reason:** the action cannot simply be taken back.
- **Notice mail** when assigning a person without an own mail prompt. **Reason:** the preview already says it.
- **MCP:** `customer_assign` takes groups as names (`groups` instead of `group_ids`) and objects optionally as `names`
  with `source_customer`. **Reason:** an assistant knows names, not numbers.
- **Recipients:** The checkboxes only appear after „Empfänger auswählen“. **Reason:** a fixed additional
  column wraps the lines at medium width, and the list jumps while loading.

Addendum after acceptance (20.12.2026):

- Groups of a person are changed by the administration of all customers only on the person's page („Kunden und Gruppen“).
  „Gruppen ändern“ in the list stays for all others.
- The reason for the block comes from the last log entry of the block; without a reason: „In der Benutzerliste gesperrt“.
- Log for assigning: “kind „name“; new or previous customer; no.”. For address and website connection
  without a number (they belong to the customer itself). Older entries stay as they are.

## 2026-12-19 – Release channel out of the template, new name (card 7DB10F41)

- **Decision:** `NEWSLETTER_RELEASE_CHANNEL` (before `…_KANAL`) is no longer in `.env.example`. Without a line
  `stable` applies as long as no version is remembered yet, and `update.sh` then enters that; existing installations without a line stay
  `rolling`. Replaces the template entry of 18.12. Changing is still with `settings.sh`, not in the administration.
  **Reason:** The value need not be fixed before startup; the administration cannot deliver it, `update.sh` reads it
  without a running program.
- **Old name:** is read, the `.env` is not rewritten. If `stable` checks out scripts of an older release
  that only know the old name, the update adds it. **Reason:** otherwise the installation would fall back there to
  `rolling`.

## 2026-12-19 – Website key only from the key file now (card FB752439)

- **Decision:** In the administration the website key only arises via „Schlüsseldatei erzeugen“ (card „Adresse
  in E-Mails“). The typing field on „Einstellungen“ is dropped, `POST /verwaltung/api/einstellungen` no longer accepts a key
  (empty still means “remove connection”). Turnstile is not a mandatory partner of the key; without a secret
  the security check rejects without asking Cloudflare. The write place for the generated key is also
  `angaben_setzen` (sets `website_uebernommen`, is in the log). Existing keys and the one-time takeover
  from the server configuration stay.
- **Reason:** Two ways to the same value; after the generated file without Turnstile every save of the page failed
  (422). A generated key is long enough and never duplicate, the checks for typed values are dropped.

## 2026-12-20 – E2E: one environment for every program start (card 8634AD31)

- **Decision:** Server, subcommands and MCP process of the E2E tests start via `program()` in `tests/e2e.rs`;
  only tests that deliberately check a deviating environment build their start themselves.
- **Reason:** Remainder from “merge duplicates”: the same environment was there four times and had already drifted apart.

## 2026-12-19 – Limits on granting and removing permissions (card 4D51570F, part 1)

- **Decision:** One central check (`rechte::Zugriff::covers`): nobody grants, changes or removes more than
  they may themselves; when changing a group the state before and after counts. Only a superadmin changes superadmins,
  also with only one customer (the automatic promotion on blocking is dropped). Every person needs at least one
  group; „Entfernen“ removes the membership at the customer, without a further customer access is blocked (not
  deleted). Every chat tool requires the chat permission and the same permission as in the administration; the area is the
  intersection. MCP tools for managing persons are not added in this part.
- **Reason:** Concept `docs/konzept/rights.md` (card 7425E3BB, accepted). Before, one's own permission could be
  exceeded, and the chat was allowed more than the user interface.
- **Consequence:** Own groups with chat permission without administration permission (for instance without „Versände freigeben“) lose the
  respective tool until the checkbox is set.
This also drops the addendum “Whoever inherits the rights of the last operator person on their blocking” to the sign-in.

## 2026-12-20 – Unsubscribing: one function also for the person's entry (card 344A1204)

- **Decision:** Besides `unsubscribe_abos` only `unsubscribe_contact` (`src/abos.rs`) sets the person itself to
  “unsubscribed”; unsubscribe link and administration call both, open requests including address change are cleared at once.
  Replaces for unsubscribing the mention of `mark_unsubscribed` (19.12.), which was dropped with stage C.
- **Reason:** The two queries had drifted apart: via the link an open request stayed.

## 2026-12-19 – Addendum from acceptance: environment only in `config.rs`, image rule reads `src`, one message (card B30C77D5)

- **Decision:** Report address, test addresses, photo sources and import folder are only read by `config.rs` (also the list of
  obsolete variables). `fotos::images_allowed` reads the attributes of an `<img>` individually and evaluates the first `src`.
  All three entry points report `fotos::IMAGE_RULE_MESSAGE`; the assistant only appends its next step.
- **Reason:** K11 belongs to this card (replaces “later” in the entry “One rule, one place” of 19.12.). The text search for “src” rejected valid
  images (`srcset` before `src`) and let `data:` images with `data-src` through. An HTML parser as a new dependency is not worth it
  for this one check.

## 2026-12-20 – ZIP only with the crate `zip` (card FBC64D4F)

- **`import::zip_lesen` reads with `zip::ZipArchive`**; the own reader and the direct dependency `flate2`
  are removed. Replaces the point “small own ZIP reader” of 4.12.
- **Reason:** `zip` has been in the program since `54e8120` anyway (`src/website_files.rs`); two solutions for ZIP
  are one too many.
- **Unchanged:** 50 MB per file, checksum, German messages, unknown CSV aborts, a
  password anywhere in the archive rejects everything.
- **Known deviation:** If two files with exactly the same path are in the archive, `zip` reads only the
  last one (before both). An export from Mailchimp does not contain that.
  In addition `zip` reads an archive with foreign bytes before or after it, instead of rejecting it with „kein ZIP oder
  unvollständig“; the lines read are correct.

## 2026-12-19 – Assign tags with or without confirmation, groups (card BD23868F, part 1)

- **Decision:** The newsletter tag is not a row in `tags`, but the subscription itself (`contacts.status`, mirrored in
  `abos`). It is only offered as long as the customer has exactly one newsletter. **Reason:** no second
  assignment next to the existing one; several newsletters are only moved into the subscriptions by stage D.
- **Decision:** “Without confirmation” writes the tag and additionally an entry with `ohne_bestaetigung`
  (version `staff`, source administration or assistant). Sending, opt-out link and proof thereby stay the same.
  Never confirmed addresses are skipped in doing so.
- **Decision:** Whoever has unsubscribed from the newsletter is skipped for **every** tag, with and without mail.
  **Reason:** in doubt no mail; only the person themselves can undo an unsubscription.
- **Decision:** Confirmation mails on assigning go via the queue `confirmation_queue` in the
  send run and count towards the limits of the mail server. Finally rejected ones stay („erneut senden“),
  the open request is taken back.
- **Decision:** The silent “set tag by hand” is dropped. Tags set that way earlier stay visible and
  still trigger no mail. **Reason:** exactly one way to assign.
- **Decision:** Setting tags and changing groups needs `kontakte.aendern` for all newsletters, the newsletter tag
  only for its newsletter; the group tools require, like all (card 4D51570F), chat and administration permission. Groups never change who gets a mail.
- **Open for later parts:** Groups and „Tag entfernen“ for several addresses in the user interface (today
  assistant or individually on the address), filters, renaming to „Rollen“, replacement of the button „Empfänger
  abmelden“ by removing with a reason.
- **Decision:** If the only newsletter still carries the preset name „Newsletter 1“, its tag is called „Newsletter“.
  **Reason:** the preset name is internal and appears nowhere.
- **Decision:** The recipient list has exactly one selection. „Tag setzen“ and (only for superadmins) „Anderem
  Kunden zuweisen“ (card 8466046A) act on the same ticks; the button „Empfänger auswählen“ is dropped.
  On the move an address leaves the contact groups of the old customer, a waiting confirmation mail goes along.

## 2026-12-20 – Permissions per customer: reason per blocked group, „entfernt“ next to „gesperrt“ (card 4D51570F)

- **Decision:** The server names the reason per blocked group (`Zugriff::beyond`, the same check as
  `covers`). Blocked checkboxes are dashed and filled throughout the administration.
- **Decision:** Removing at the only customer still only blocks access, but remembers `users.removed_at`
  (migration 0038, additions only). The list shows „entfernt“ instead of „gesperrt“; blocking and unblocking delete the
  mark. A person who is only blocked can still be removed.
- **Reason:** Acceptance 20.12.: After removing, the state could not be distinguished from a block.
- **Open (Lino):** Whether „Sperren“ stays next to „Entfernen“. Until then both stay, with an explanation above the list.

## 2026-12-20 – Daily backup on setup (card 498B4CF0)

- **Decision:** `setup.sh` (Swarm and Compose) asks once about the daily backup; `scripts/daily-backup.sh`
  writes `/etc/cron.d/newsletter-daily-backup` (03:15, as owner of the `.env`) and at night runs the same way
  as `update.sh` (`NEWSLETTER_BACKUP_COMMAND`, otherwise `backup-db.sh` or `backup.sh`). `healthcheck.sh --setup` only counts
  a cron file that points to the own `.env`; a foreign one is never overwritten. Nothing about it can be changed via
  `settings.sh`: switching off means deleting the file, every run reads the values fresh from `.env`.
- **Reason:** `healthcheck.sh` reported the backup as open without a script being able to set it up. No second
  backup way (entry of 16.12.).

## 2026-12-20 – Shared mail servers for several customers (card E452AA2C)

- **Decision:** Built according to the recommendations of the concept „Globale Mailserver“ (branch
  `docs/global-mail-servers`). The acceptance of this concept by Lino demanded on the card was not there; the
  assignment demanded building and merging. No deploy. The code is reversible by revert; in the database
  only as long as no shared server is created (the previous version cannot cope with a server without a customer).
- **Decision:** A shared mail server is a row in `mailserver` without a customer. Release and own sender
  are next to it per customer; “all customers” also applies to ones created later. The view `customer_mailservers` is the
  only source for who sees which server with which sender and default. **Reason:** sending, sign-up and
  administration cannot drift apart.
- **Decision:** Only whoever administers all customers creates, changes, releases and deletes. Customers see name, sender
  and limits, no credentials. A default is never chosen by itself.
- **Decision:** Withdrawing and deleting are blocked as long as a customer uses the server as default or a
  send is open; the message names the customers. The limits per server apply to all customers together.
- **Decision:** The assistant never sets passwords and does not change the destination of a used server.
- **Decision:** Everything on the page „Mailserver“, no second page.
- **Open compared with the concept:** Approved sends do not freeze the checked server configuration, and
  finished reports do not keep the server name; both behave as so far with own servers.

## 2026-12-20: Changes to a used shared mail server (card E452AA2C, after acceptance)

- Decision: If a customer uses the server (default or open send), a new destination, password or a
  new sender is only saved when a test mail with exactly these details went out to the changing person.
  Approved sends keep sender and server; if server, port, encryption or user change,
  they are paused and deliberately resumed. Reports keep the server name.
- Reason: concept „Globale Mailserver“, page 2. An automatic test mail on saving needs no second
  operating step and checks password, destination and sender together.
- Applies only to shared servers; a customer's own servers behave as before.
- With this done: the two points “Open compared with the concept” above. Still open: the “operating status” on the
  customer card; an outage appears on the affected send and in the overview.

## 2026-12-20 – Every person editable in every state (card 325F6B9C)

Extends “Assign persons across all customers” (18.12., card 8466046A).

- **One page per person for all with „Benutzer verwalten“:** `#/personen/person/{id}`. Whoever administers all customers sees
  all customers of the person, the administration of one customer only its own and only its members. **Reason:** one way for
  all instead of a list with buttons for some and a page for others.
- **The list has only „Bearbeiten“ per person.** Groups, blocking, unblocking, setup link and removing are on
  the page; the window „Gruppen ändern“ is dropped. Inviting stays on the list.
- **The administration changes the sign-in address directly**, without a confirmation click of the person. Whoever is already set up and
  not blocked receives, after a prompt, a notice to the old address; open links there expire.
  **Reason:** The most frequent occasion is a typo or a lost mailbox; a click on the old or new
  address would then not be possible.
- **Blocked persons can be changed like all others.** Only “assign to another customer” still requires
  unblocking first; adding and removing works.
- **One's own page is read-only regarding access** (change under „Mein Konto“).
- **„Verwaltet alle Kunden“ is only granted by whoever has it themselves,** not to oneself, and only to someone with a passkey or
  second step to the password.

## 2026-12-20 – Server folder only with branch `deploy`, without history (card 9CF3423A)

- **Cloning and fetching:** `git clone --depth 1 --single-branch -b deploy`; new operating files with
  `scripts/pull-deploy.sh` (`update.sh` uses the same function), not with `git pull`. Reason: without this the
  server fetches every branch including images and PDFs (about 800 MB instead of under 1 MB).
- **Existing:** in place (since 22.12. `update.sh` does this itself, see below). Reason: `.env`,
  `backups/` and own branches need not move.
- **Check for own commits:** beforehand the whole history only of `deploy` is fetched (small). Reason: after a
  shallow fetch by hand an unchanged folder looked like one with own commits. The version tags `v*`
  alone held about 370 MB fast.
- **Backups** stay in `backups/` in the project folder; number via `NEWSLETTER_BACKUP_KEEP` (default 14). Reason:
  it was already limited, only not adjustable; `update.sh`, `healthcheck.sh` and `restore-db.sh` work there.
- **No large PDFs/images** to commit any more (from 200 KB onto the card); history is not rewritten. Merged
  branches are deleted. Reason: every full clone loads them too.

## 2026-12-20 – An own mail server becomes shared afterwards (535C313E)

- **Decision:** Whoever administers all customers turns, when editing, a customer's own mail server into a
  shared one. It stays the same row: password, limits and open sends still hang on it; if it was
  the default at the customer, it stays so. The reverse way is not provided. **Reason:** Otherwise one would have to create the server
  anew and enter the password anew; backwards it would be open which customer the credentials belong to.
- **Decision:** On releasing, credentials and sender stay unchanged, and already approved sends of the
  previous customer keep the checked state. **Reason:** changes to a used shared server need
  a test mail (E452AA2C); releasing must not bypass that.

## 2026-12-20 – Check connection and DNS: on „Mailserver“, without mail (535C313E)

- **Decision (assignment Lino 20.12.):** „Verbindung testen“ per mail server checks connection, login, sender and
  the domain records SPF, DKIM, DMARC and MX. Replaces for these four records “The automatic check comes onto the
  page ‚Zustellung‘” (18.12., package A from `konzept/zustellbarkeit.md`). Check mail, reverse resolution and block lists
  stay with package C; a later page „Zustellung“ shows at most the state and refers here.
  **Reason:** The check belongs to setting up the server, and it is in exactly one place.
- **Decision:** For the sender the program only announces `MAIL FROM` and takes it back; the
  stored state is checked. **Reason:** No mail, and the stored password never goes to an unsaved destination.

## 2026-12-20 – Overview pages without vertical scrolling (card CF59EC27)

- **Decision:** From 1024 × 640 a page with a long part (`.page-scroll`) is exactly as high as the window;
  only this part (list, cards) scrolls, header, filters and buttons stay. One shared way in
  `verwaltung.css`, no height calculation per page. Draft and send stand side by side from 1280 px
  (`.page-columns`); for the draft: writing, preview, „Test und Freigabe“. Smaller windows and phones
  scroll as before.
- **Reason:** Lino 20.12.: “either at the top or bottom a bit is covered and one always scrolls back and forth” („entweder oben oder unten ein Stück verdeckt und man scrollt immer hin und her“).
- **Settings and My account** are long forms, not overview pages; they keep scrolling. Without
  scrolling it would only work there with tabs (rebuild, not part of this card).
- **For the draft the height belongs to the text field** (acceptance 20.12.): Side by side, the tag selection is collapsed
  („Tags wählen“), the sentence about who gets the mail is always there. The text field is at least
  260 px high at 1280 × 800 (about 12 lines, before 6) and can be dragged larger; then the column scrolls, not the page.
- **Evidence:** `e2e/layout.mjs` measures every page at 1440 × 900 and 1280 × 800.

## 2026-12-20 – Tests wait for state, not for time (card A1355D21)

Decision: Tests do not sleep a fixed time to wait for something. “Nothing happens” is checked after
a control action triggered afterwards has arrived through the same way (`wait_for_outbox`,
`wait_for_delivery_pass` in `tests/e2e.rs`); otherwise the state is polled (with an upper limit).
Reason: Fixed waiting times are too short on slow runners and wasted on fast ones.

## 2026-12-20 – Filter recipients (57365F12, concept 8)

- The list and MCP `contacts` use the same page query and the same sentence. Export and selection of all matches
  also use `ContactFilter`, so that no way evaluates the three tag compartments differently. Old links with one tag
  or one status stay readable. In the address lists are comma-separated values, in MCP fields of values.
- A tag belongs in one compartment each. Only „Treffer anzeigen“ takes over the preview, so that a cancel leaves the list
  and the back history unchanged. Groups and origin are limited to read permissions for all newsletters.
- The period includes both calendar days in Europe/Berlin. The upper limit is the start of the next day, so that
  on the day of the time change the right entries count even with 23 or 25 hours.

## 2026-12-20 – Everything editable later (card D3F4F627)

- **Decision (assignment Lino 20.12.):** A paused send can be changed in subject, text and HTML, not
  in recipients and mail server. After a change it only continues when a test mail of this version has gone out
  and its approval code has been entered. The report names when it was changed and how many have the earlier version.
  **Reason:** The approval still applies only to exactly the checked version; nobody changes what has already been delivered.
- **Decision:** A finished, sent newsletter stays unchanged; „Als neuen Entwurf übernehmen“ copies
  content and recipient selection. **Reason:** It and its report are the proof of who received what.
- **Decision:** Via the assistant, changes to group permissions, to feedback and check addresses and to
  the address in e-mails need the person's yes (`confirmation_code`). Turnstile secret and website key do not exist
  there. **Reason:** These values determine who may do what and where mails and links go.
- **Decision:** Fixed identifiers (customer, tag) and the address of unsubscribed, cleaned or pre-registered
  recipients stay unchangeable. **Reason:** identifiers are in links; consent belongs to the address.
- **Excluded:** Address groups do not yet have a page in the administration (postponed second part of
  BD23868F); the identifier of a newsletter stays with the assistant.
- **Consequence on rollback:** An older version of the program does not know the lock after a text change and
  would resume a paused send changed this way without a new test mail.

## 2026-12-20 – Mailchimp import takes over tags, otherwise only columns with a destination (card BCFD0D25)

Concept `docs/konzept/mailchimp-import-tags.md`, accepted by an acceptance agent.

- **Columns:** `TAGS` and, as before, the proof of consent. Names, notes, rating, language, interest groups
  and additional fields not: the data model has no destination for them. The dry run names them.
- **Origin `import`, no row in `tag_anmeldungen`:** The person did not register the tag themselves; sending
  to tags and opt-out rule stay unchanged.
- **No tag** if there is already an entry for person and tag (also withdrawn) or the person is unsubscribed
  or permanently excluded. Reason: the import switches nothing back on.
- **Permissions as with assigning by hand** (`kontakte.aendern`, for creating `newsletter.verwalten`, for all newsletters);
  without them only the addresses are imported.
- **Repeated import** fills empty proof fields only for persons with origin `mailchimp-import`.

## 2026-12-20 – SPF is only green if the record names the mail server (card 535C313E)

- **„In Ordnung“** means: the record allows an address to which the name of the outbox resolves (`ip4`, `ip6`,
  `a`, `mx`, `include`, `redirect`, at most ten lookups).
- **„Falsch“:** the record blocks everyone (e.g. only `-all`). **„Offen“:** everything else. Many providers send via
  other addresses than the outbox; “wrong” would be guessed there.
- **Not evaluated:** macros, `exists`, `ptr`. If something like that is before the match and rejects, it stays “open”.
- **DKIM without selector:** no record to copy, only the explanation where name and value come from.

## 2026-12-20 – Page per person: one word per thing, dormant assignment visible (follow-up demand card 325F6B9C)

- **The user interface says „Person“,** no longer „Benutzer“ (tabs, inviting, log, messages). The field is called
  „Anmelde-Adresse“ as in messages and history; greyed-out groups are „Nicht änderbar“, so that „gesperrt“ means only the
  state of a person.
- **„Entfernen“ at the last customer keeps the membership** (unchanged). The page says so: hint „Ruht: …“
  once above the customer cards, block reason in words instead of „Letzter Kunde entfernt“, no success message „kein Zugang mehr
  zu X“ next to it. **Discarded:** deleting the membership, because „Entsperren“ should give back access as before.
- **The history names customer and content** and shows four entries, at the press of a button all (at most 200).

## 2026-12-20 – Draft view: a draft saves by itself (card 75584588)

- **A draft saves by itself,** one second after the last input, one request after the other. The header
  says „Gespeichert vor 2 Minuten von Anna“ or „Nicht gespeichert“; if it fails, it is retried every ten seconds,
  and test mail and approval stay locked until it is saved. Reason: whoever has not saved a change
  otherwise approves a different version than they see.
- **„Entwurf anlegen“ stays a click** (otherwise half drafts arise from every tap). **A paused send**
  keeps „Speichern“: every saved version locks the approval until the next test mail, that should stay a
  decision.
- **Outdated saving is rejected (409):** Every save names the version it is based on (`base`,
  the fingerprint of the draft). If someone else or the assistant has changed it in the meantime, it says who, and the person
  chooses „Neu laden“ or „Meine Fassung speichern“. Nothing is ever silently overwritten.
- **Who saved last** is on the draft (`edited_at`, `edited_by`). The log combines the changes of
  one person to the same draft within 30 minutes into one entry, otherwise every
  keystroke would be there.
- **The recipients only go along if they were changed:** A deleted tag in the draft must not block saving the text.
- **Test mail protection against double click** applies per version (fingerprint), not per draft: the same version twice
  within three seconds sends one mail, a changed version again immediately.
- **Layout:** content | preview | send (recipients, sender, spam estimate, below always visible test mail,
  code and approval) at at least 1280 px. Below that „Versand“ is at the top, then the switch Inhalt/Vorschau; a
  tap on it brings the chosen view to the top. Full screen exists only from 1280 px; on the phone the
  tab „Vorschau“ replaces it. **The step bar is in the column „Versand“,** as described on the card, not in the header
  as in the concept image: the card text applies.

## 2026-12-20 – Mail building blocks and image block (cards 7B5355B7, 9BBD31B3)

- **The program builds the mail, never the interface:** blocks go to the server as JSON; the HTML and text versions
  are generated in `mail_blocks` (saving via HTTP and MCP, preview in the editor via `/mail-blocks/render`). This way
  the same blocks from administration and assistant give the same mail, byte for byte. With blocks, the interface sends
  no HTML along.
- **The text version follows the mail** until someone ticks „Selbst schreiben“; a new draft and the first blocks
  of a mail without text start that way. A plain text draft that gets blocks keeps its text as its own.
- **Inserted HTML replaces the blocks only after asking** („In HTML umwandeln?“); „Rückgängig“ brings them back.
  With blocks, the HTML is read-only.
- **Image block only from „Medien“:** via link (recommended) or embedded (`cid:media-<token>@newsletter`, part of the
  mail). The token in the cid keeps „Verwendet in“ of the media working. The description belongs to the image in „Medien“,
  not to the block: written once, it applies everywhere.
- **No description, no test mail** (so no approval); the message names the block; the spam estimate
  names it too. **From 300 KB of embedded images** the spam estimate warns, but blocks nothing.
- **Before the test mail the server rebuilds the mail from the blocks:** a description changed under „Medien“ or
  a replaced image is therefore in the test mail, and the approval code belongs to exactly this mail. The draft page
  takes over the newly built version without reporting „inzwischen geändert“ if nothing else differs.
- **In the editor and in the preview, embedded images appear via their link:** a page has no mail parts.
- **The styles of the mail also apply in the editor:** the security policy of the administration forbids `style`
  attributes; the editor therefore sets the styles of the blocks through the browser's style object instead of
  loosening the policy.
- **One editor everywhere:** places only state which kinds they allow (`allowHtml`); pages for readers get no
  HTML (addendum `docs/konzept/mail-editor-everywhere.md`).
- **The fingerprint of a draft stays without blocks:** the blocks determine HTML and text, which are already in
  it. Another field would only have invalidated old approval codes.
- **Earlier versions:** before saving, the previous state is kept if it is older than two minutes, someone else (or
  the assistant) saved last, or the blocks are being dropped; before restoring, always.
  The last 30 per draft, identical content not twice. **Reason:** self-saving without a way back otherwise loses the
  whole text on one wrong move; „Rückgängig“ in the editor only helps until the next reload. Restoring, like every
  change, blocks approval until the next test mail.

## 2026-12-20 – Media replaces the photo store (card C239C2E6)

- **Table `media`, `fotos` stays.** The migration only adds; at startup and hourly, photos missing in `media` are
  taken over (including those an old image created after a rollback). Deleting removes both rows. Limit: what is
  uploaded in the new version is unknown to an old image.
- **Storage layer: an interface and one implementation („Datenbank“) (21.12.).** The bytes of an image (current and
  previous version) now only pass through `media::storage::MediaStorage` (`read`, `write`, `remove`, each per slot
  `Current`/`Previous`). The implementation built is `DatabaseStorage` (columns `data`/`previous_data`, now nullable);
  the sizes are in the columns `bytes`/`previous_bytes` (migration 0056), so that lists and totals work without reading
  the bytes. Serving, uploading, replacing, restoring, deleting and the daily cleanup of previous versions go through
  the interface. Two places still copy or delete directly in the database (handover to another customer, customer
  deletion); they are marked in the code. A second implementation (file storage or S3) is **not** built: it waits for
  Lino's answer to question 3AEC84FC on the card. The links do not depend on the storage location.
- **Website side (PHP library): links keep `?action=photo`,** so that older copies of the library continue to show
  images. The new library can additionally do `action=media`.
- **Replacing and restoring discard the test mail** of the drafts with this image: only what has been seen gets
  approved.
- **Uploading as Base64 in JSON** (at most 21 MiB per request): the same CSRF rules as all changes.
- **`Cache-Control: max-age=86400`** instead of one year immutable, otherwise „Ersetzen“ would not arrive.
- **Permission limit:** a person can neither replace nor restore nor delete an image that is used in a newsletter they
  may not edit (administration and assistant; otherwise they would change other people's mails too). Viewing, copying
  the link and changing the description remain possible.

## 2026-12-20 – Collapsible sidebar, draft without width cap (card 9C68877E)

- **Decision:** from 1024 px the sidebar collapses to a strip with icons (64 px): button at the top left or ⌘B or
  Ctrl+B, remembered per browser. The model is the sidebar of shadcn-svelte (state, icon bar, tooltip, keyboard
  shortcut), built into the existing shell. The generated components were not adopted: they would bring a second
  mobile drawer and about 25 files. The customer selector exists only expanded; the icon button expands and puts the
  focus on it. The active customer is then shown in the header bar.
- **Draft and send** (`.page-columns`, from 1280 px) no longer have a width cap; lists and forms keep it so that
  lines stay readable.
- **Reason:** Lino 20.12.: "The sidebar should be collapsible" („Seitenleiste soll einklappbar sein“), "The width is
  used too little" („Breite wird zu wenig genutzt“).

## 2026-12-20 – A tag is a recipient filter, whatever its origin (card 5D74036B)

Lino 20.12.: "Of course they should count. Tags = filtering for the recipients" („Natürlich sollen die Zählen. Tags =
Filterung für die Empfänger“). Replaces the recipient rule from "Versand an einen Tag" (18.12.) and the consequence in
"Mailchimp-Import übernimmt Tags" (20.12.).

- **Recipients per tag:** tag on the person **and** (subscribed to the newsletter of the send **or** an own sign-up
  that was not withdrawn); never those permanently excluded. **Reason:** subscribers have consented to the newsletter,
  the tag only narrows down. Without a subscription, the pre-registration consent alone still applies.
- **Footer:** reached only through the subscription → newsletter footer with „Abmelden“, tag not named. With an own
  sign-up → „Austragen“ as before. **Reason:** imported people never "signed up", and after „Abmelden“ nothing may
  arrive any more.
- **„Austragen“** now removes all tags of the mail through which they would reach the person (for subscribers also
  imported and manually set ones). **Reason:** otherwise the same mail would come again through the second tag.
- **Preview and test mail** show the newsletter footer as soon as someone is reached only through the subscription.
- **No migration:** only the selection changes, existing data counts immediately; an older image reads the same.
- **Open (addendum 20.12. 19:12, separate step after the release):** "without tag", pre-registration list as its own,
  named recipient group.

## 2026-12-20 – Customers become newsletters (concept, waiting for Lino's yes)

Requirement (Lino, 19:24 and 19:27): separation is by newsletter, newsletters can be grouped, permissions run through
groups; each newsletter has its own address list, no global one. Concept: `docs/konzept/newsletter-list.md`.

- **Proposal:** the customer record becomes the newsletter one to one (no address is copied, links and keys stay).
  Reason: the separation by customer is already exactly the separation a newsletter needs.
- **Proposal:** groups on one level only for order and access; permissions as roles defined once, per newsletter or
  group. Rejected: nested groups (no longer comprehensible), shared address list (requirement).
- **Replaces after the yes:** the separate mail for pre-registered people and the confirmation per list including
  "unsubscribe from all" (entries of 10.12. and 17.12.). Until then these still apply.
- **Not built until the yes:** new features around "customer"; tags as recipient filter continue.

## 2026-12-20 – Forms and addresses: addendum to the newsletter concept (card 0192E472)

Requirement (Lino, 20:10): form also without a tag; visible per sign-up through which form it came; only one
confirmation per newsletter, never one for a tag; notes per address. It is built on card 2C527233.

- **Proposal:** no second mail as long as the confirmation link is valid (7 days); after expiry a new sign-up sends
  one again. **Rejected:** never again a mail, because a lost mail would lock the address out permanently.
- **Proposal:** the sign-up history keeps the form name even if the form is deleted; notes belong to the entry in the
  newsletter, not to the address across all newsletters.
- **Lino (review 0FA3476B, 20.12. 20:23):** pre-registration („Vormerken“) was never in use. It is dropped with the
  rebuild, without a transition; `preregister` is dropped. The migration aborts if someone is only pre-registered after
  all. Questions 1–4 and 6–9 are open.
- **Lino (review 6193FF62, 20.12. 20:28):** mail templates accepted; built separately, per newsletter and tag, without
  a customer level and without a pre-registration mail. Question 8 of the newsletter concept is therefore not
  considered answered.

## 2026-12-20 – Newsletter concept accepted (review 3971B71F, Lino 20:36)

Accepted without comment, so all recommendations (questions 1–4 and 6–9; question 5: pre-registration was never in
use). The rebuild is done in steps; steps 1 and 2 on card 3BAF0BDA. The entries above on the concept thereby apply.

## 2026-12-20 – Delivery analysis: IMAP first, POP3 only as fallback (card FBE7AD78)

- **Decision:** bounces are fetched via IMAP (preselected, inbox and spam folder). POP3 is the second choice for
  providers without IMAP; the program never switches by itself. Replaces "POP3" from the entry of 18.12.
  Lino's requirement of 3.12.: "preferably IMAP, POP3 as fallback" („bevorzugt IMAP, POP3 als Rückfall“).
- **Reason:** IMAP also sees bounces in the spam folder. Mailpit cannot do IMAP; the tests get a server mock for it
  (no further test server, guideline "only mocks and Mailpit").
- **Decision:** the page says „Spam“ only if the mail server's reply says so explicitly. Every other unknown
  rejection is called „Abgelehnt, Grund nicht erkannt“. **Reason:** a guessed reason answers the "why" wrongly.
- **Decision:** logging in to the fetch mailbox becomes a step in „Verbindung testen“ (card 535C313E); only the probe
  that sends a mail gets its own button. **Reason:** no second check button for the same login.

## 2026-12-20 – One default mail server, assignment per newsletter (card 9BF35111, Lino 22:04)

Requirement (Lino, answer to the question about the way back when making a server global): "There are no customers any
more. There should only be one default and then those that can be assigned per newsletter" („Gibt ja keine Kunden
mehr. Es soll nur noch einen Standard geben und dann die die man pro Newsletter zuweisen kann“). "Newsletter" here is
today's customer (concept `newsletter-list.md`: the customer record becomes the newsletter).

- **Decision:** every mail server belongs to the installation. There is no „eigener / für mehrere Kunden“, no
  permission per customer and no own sender per customer any more. Only someone who manages all newsletters may
  create, change, delete and choose the default. **Replaces** the entries of 20.12. "Gemeinsame Mailserver für mehrere
  Kunden" (permission, own sender, default per customer) and "Eigener Mailserver wird nachträglich gemeinsam" including
  its "no way back": there is nothing left to convert.
- **Decision:** exactly one default for the whole installation. Each newsletter can be assigned a different server;
  without an assignment the default applies. The assignment is changed by whoever has `mailserver.verwalten` there.
  **Reason:** requirement; a new newsletter sends immediately, without its own server.
- **Decision:** the selection „Versenden über“ is dropped in the draft. A draft sends via the server of its
  newsletter; a new assignment switches open drafts over (then a new test mail is needed). Approved sends keep the
  checked server. **Reason:** this way choosing the server exists exactly once.
- **Decision (conversion, migration 0057):** nothing sends differently afterwards than before. The installation's
  default becomes the server through which the first customer (smallest number) has sent so far; every other customer
  that sent via a different server gets it as an assignment. A customer's own sender on a shared server becomes a
  separate entry with the same credentials and this sender („Bezeichnung – Kunde“), because there are no senders per
  customer any more. A customer without any server afterwards sends via the default.
- **Way back:** only add (expand); old columns and `mailserver_customers` stay until cleanup. The previous image keeps
  running and sees all servers as shared; creating an own server no longer works there.

## 2026-12-20 – Protection against automated sign-ups with the Torwache core (card C613767C)

- **Decision:** the protection is a module from the core of Torwache (crate `verification`, fixed Git revision), not a
  separate service. It can be switched on per customer under „Einstellungen“, then per entry path: signup page under
  the system address, signup page under the own domain, forms on the website. Each path of a customer is one
  integration of the core (`c<id>-<weg>`); the same switches and numbers via MCP (`signup_protection`,
  `signup_protection_save`). **Reason:** Lino 20.12. 21:33/21:39 ("Torwache as a module in the newsletter system",
  „Torwache als Modul im Newsletter System“); the core decides, counts and totals, the program only holds rows (no
  second calculation).
- **Decision:** the key of the challenges is random per installation (table `einstellungen`), the verification secrets
  per path are derived from it; used challenges, numbers and switches in separate tables (migration 0042). **Reason:**
  several replicas share the database; none of this leaves the program.
- **Decision:** if the protection for forms is on, it replaces Cloudflare Turnstile in the form code; the code then has
  to be inserted again (note on the card). The PHP library (website server) stays with Turnstile: there no browser of
  the reader computes for us. **Reason:** two checks in the same form would be two solutions for one problem. Whether
  Turnstile is dropped entirely is for Lino to decide (review on the card).
- **Decision:** a path that is off demands no challenge and counts every sign-up as accepted; without an own domain or
  without a registered website the path is called „noch nicht eingerichtet“. **Reason:** Torwache decision
  "switched-off integration": nobody gets stuck on a switched-off path, the statistics still show it.

## 2026-12-20 – Person without invitation mail, reset access (card A47DE3A2)

- **Creating without mail:** whoever may manage people unticks „Per E-Mail schicken“ when creating and is shown the
  link. The same later on the person's page („Link zum Weitergeben anzeigen“), only as long as the person has never
  set up and never signed in; this does not exist for oneself. Whoever manages all customers only gets a link from
  people with the same permission. **Reason:** the link is an access; whoever has it sets up the account.
- **The assistant never shows a link.** `person_create` creates and at most sends the mail; `person_access` with
  `reset_access` sends the link to the person's address. **Reason:** a link in the chat would be an access in the
  history.
- **Reset = new link with a marker** (`setup_links.replaces_access`). Until it is used, the old access applies; when
  the link is used, the password and all passkeys except the new one are removed and open sessions end. **Rejected:**
  deleting the access immediately, then the person would be locked out if the mail got lost.
- **Honest message:** creating with mail and sending the link wait for the mail server and report if the mail did not
  go out (502 or `mail_sent: false`); the person is then created nevertheless.
- **The confirmation of the mail prompt stays:** only creating without mail needs none, since no mail goes out.

## 2026-12-20 – Multiple selection for drafts: delete and assign, one component (card 706E4407)

- **Decided (Lino, 20.12. 12:59):** new only for drafts: tick, then „Löschen“ and (for whoever manages all customers)
  „Anderem Kunden zuweisen“. Sends, audit log, tags and people get no selection. Selection bar, checkbox and „Alle
  auswählen“ are one component (`SelectionBar`, `SelectableCard`, `Selection`) for recipients and drafts; there is no
  "select" mode („Auswählen“).
- **One way to delete:** `Store::delete_drafts` for the interface (`POST /verwaltung/api/drafts/delete`), a single
  draft and the assistant (`draft_delete`). Without confirmation nothing happens. It only deletes what is still a
  draft; approved and sent ones stay and are named in the message. Permission: whoever may edit the draft.
- **Drafts to a tag** can only be deleted by someone who has the edit permission for all newsletters (like editing
  itself); otherwise nothing is deleted and the message says why. Such drafts have no checkbox for others.
- **Numbers already deleted or not reachable** count as „nicht mehr da“ and do not stop the others (interface, second
  tab); the assistant gets „gibt es nicht“ as with all tools, and nothing is deleted.
- **The bar sticks at 68 px,** below the 60 px high header (previously 8 px: it slid behind it).
- **Images** are attached to the card, not in the repo (`make draft-selection-images`).

## 2026-12-20 – Audit log as its own page (card D39D6B66)

- **One place:** own menu item „Protokoll“ under „Verwaltung“ (permission `benutzer.verwalten`). The tab in „Personen &
  Rechte“ is gone, `/personen/protokoll` redirects.
- **One catalogue** (`src/audit.rs`): every action with area and German sentence. Page, page per person and assistant
  take the texts from there. A new action without a catalogue line shows up in the test and in the debug run.
- **No own customer filter:** the audit log always shows the customer chosen in the bar, like every other page.
  **Rejected:** a second switcher in the filter (deviation from the concept), it would be the same way twice.
- **The filter bar** of „Empfänger“ and „Protokoll“ is one component (`FilterBar.svelte`); the selection is in the
  URL.
- **No recipient addresses when reading:** stored rows stay as they are; when displaying, the address is removed, the
  link „Empfänger ansehen“ leads to the person.
- **Interface** `GET /verwaltung/api/audit-log` (replaces `…/protokoll`), tool `audit_log` with the same filters.

## 2026-12-20 – Tag list: narrow list, „Noch niemand“ instead of „0 Personen“ (card 7E084740)
- **Decision:** the tag list is at most 880 px wide, the column is called „Personen“, and a tag without people shows
  „Noch niemand“ in grey without a link. Only this list changes; the counters in filters and dialogs stay.
- **Reason:** on wide screens name, number and „Bearbeiten“ were far apart; a link to an empty list leads nowhere.
  Lino accepted the proposal on 20.12.

## 2026-12-21 – Overview with three charts: one source, warnings as a fixed line at the top (card BB3B43B3, build 8)

- **Decided (Lino, 20.12., concepts `overview-charts.md` and `overview-widgets.md`):** the overview shows at the top a
  line with the warnings, below it today's numbers, three charts (subscribed recipients, sign-ups and unsubscribes,
  latest sends) and „Letzter Versand“. A click on a chart opens the large view with exact numbers on hover or with the
  arrow keys and a table with the same numbers. The default fits on a computer (1280 × 800) without scrolling, also
  in the wider font of the CI.
- **Replaces the decision of f-c4b59d57 (warnings below the content):** back then the warning was at the bottom so
  that nothing jumps while loading. Now the line always exists, also in the placeholder („Keine Hinweise“, with notices
  „2 Hinweise: … · Ansehen“); it is always one line high, so even a late warning moves nothing. „Ansehen“ expands the
  full messages with the links.
- **One source, one way:** `GET /verwaltung/api/overview/series?range=30d|12m|all` computes in SQL from `contacts`,
  `campaigns` and `deliveries`; there is no new table. The interface and the MCP tool `overview` read the same
  function (`verwaltung::overview`), the numbers at the top (`counts`) come from there too. An E2E test compares API,
  MCP and the interface's table.
- **When someone counts as "subscribed":** on a given date, whoever had confirmed by then and had not unsubscribed
  counts. Days and months are UTC. No zeros are invented before the first entry; before the first entry the line is
  missing (empty state). „Bereinigt“, „unbestätigt“ and without confirmation never count.
- **Who sees what:** the send series only with `versand.lesen`; without the permission the tile does not exist and in
  MCP `sends: null`. With „Kunden“ and a selection, only what lies within the scope counts (`Umfang::kontakte`,
  `Umfang::versaende`). Whoever was moved to another customer is missing from the old customer's past.
- **Periods:** the button at the top switches between 30 days (daily) and 12 months (monthly); „Alles“ exists only in the
  large view (monthly, from the first entry).
- **Rendering:** pure SVG without a library. The axis of the line does not start at 0 (and the sentence below says so),
  no fill; blue for sign-ups and delivered, orange for unsubscribes and failed (light `#257de0`/`#e0601c` (orange on white at least 3 : 1; unsubscribes additionally hatched),
  dark `#338ced`/`#e76624`). Every chart has a text for screen readers and the table in the large view.
  Open and click rates remain uncounted.
- **First setup:** „Noch offen“ is at first one line („4 Schritte“, with a missing mail server with the button
  „Mailserver einrichten“) with „Alle anzeigen“ / „Zuklappen“. This way the numbers and the three charts stay in view at
  1280x800 without scrolling; only the bottom line of the empty tile „Letzter Versand“ then still needs up to 46 px of
  inner scrolling. Expanded, the part below the head may scroll inside; the page itself never. As soon as everything is
  set up, everything fits on the screen. `e2e/overview.mjs` checks this. **Reason:** Lino's decision (21.12.) on finding
  B7.
- **Rework round 2:** the chart „Anmeldungen und Abmeldungen“ stacks the columns (sign-ups at the bottom, hatched
  unsubscribes above), so that recognisable columns stand even in the 30-day default. The number in the notice line
  comes from the notice itself, not from the tile „Unzustellbar“; on the phone there is only „2 Hinweise“ with a button,
  so that nothing is cut off in the middle of a word. The dot between „Heute versendet“ and „Dauerhaft ausgeschlossen“
  is dropped where both stand one below the other.
- **Rework round 3:** if the notice list is expanded, the line at the top only says „2 Hinweise“; the details are in
  the list and not twice. In the table of the large view every date stays on one line on the phone
  („So., 22.11.2026“, for the sends „19. Dez.“).
- **Images** are attached to the card, not in the repo (`make overview-images`).

## 2026-12-21 – Form with tag for a known address: info mail instead of confirmation

- **Decision (Lino 21.12.):** whoever has already subscribed to the newsletter with confirmation and signs up again via
  a form with a tag does not wait for a confirmation. The tag applies immediately (proof „ohne Bestätigung“, with
  the text and the version of the form), and a short info mail says „Sie sind bereits angemeldet“, for a new tag with
  the addition about the tag. Whoever is unsubscribed, unconfirmed or cleaned or withdrew the tag themselves gets the
  confirmation mail as before.
- **Data protection:** the form's reply depends only on the setting of the tag, never on the address („Danke!
  Bitte schauen Sie in Ihr Postfach.“, where a confirmation is needed). Only the mail reveals the difference, and it
  goes to the address itself.
- **Abuse:** at most one info mail per address in 24 hours (`notify_log`, kind `already`). The tag is set even if the
  mail is held back.
- **Texts:** the info mail is a system mail under „Mails an Leser“ (kind `already_subscribed`, section System), with an
  unsubscribe link in the footer. Placeholder „Thema“ = name of the new tag. The default text has two versions (with
  and without a new tag); an own text applies to both.
- **Signup without a tag:** decided on 25.12., see “Info mail also without a tag, can be switched off”.

## 2026-12-21 – Rebuild step 1: wording, switcher, page „Newsletter“, groups (card 3BAF0BDA)
- **Decision:** in interface and MCP it is called „Newsletter“, not „Kunde“. The page is at `/verwaltung/newsletter`
  (`/verwaltung/kunden` redirects). Old MCP tool names and the parameters `kunde`/`customer` still apply for one more
  version and are mapped to the new names on the call. The placeholder `{{newsletter}}` applies besides `{{kunde}}`. The
  name of a newsletter and the name of its only inner list stay the same.
- **Groups:** newsletter groups are one level deep and have only a name (`newsletter_groups`, `mandanten.newsletter_group_id`,
  migration 0060, additions only). A newsletter is in at most one group; deleting a group deletes no newsletter.
  Only the operator (manage all newsletters) creates, renames, deletes and assigns, in the interface and with the
  MCP tools `newsletter_groups`, `newsletter_group_save`, `newsletter_group_assign`, `newsletter_group_delete`.
  The switcher shows the groups as headings.
- **No passkey confirmation** for groups in step 1: they change no permissions and no sending. From step 2 (group as
  target of an access) this is decided anew. Deleting asks first and names the affected newsletters (MCP: prompt with code).
- **Audit log:** creating, renaming and deleting a group are recorded on the first newsletter, assigning on the affected newsletter.
- **Archiving and deleting (card 2599BBF6) are now called** `newsletter_archive`, `newsletter_restore`, `newsletter_delete`,
  `newsletter_consent_proofs`, `newsletter_create`; the `customer_*` names apply as aliases. `media_*`,
  `signup_protection*` and `audit_log` also take the parameter `newsletter` instead of `customer`. Older audit log lines
  with „Letzter Kunde entfernt“ are still read. The HTTP paths `…/customers/…` and German field names stay until the
  cleanup step (step 5).

## 2026-12-20 – Fetches per medium (card 18296090)

- **Table `media_fetches`** (medium, day, count, time of the last fetch), nothing about the person. Counted when
  serving via `/media/…`, `/fotos/…` and the website connection; the administration's preview (`?v=`) and unknown
  links do not count. The day is the Berlin day. **Reason:** the link is the same for everyone, it is not meant to
  become open tracking (concept Media, question 6).
- **Counting does not slow down serving:** an error while counting is only logged.
- **Storage display and storage limit stay out of Media 2** until the rebuild "Customers become newsletters" is
  merged (Lino 20.12. 20:36); they are then built per newsletter, not per customer.

## 2026-12-20 – Archive newsletters and delete them permanently (card 2599BBF6)

- **Decision:** two ways, both only for operators: „Stilllegen“ (reversible, nothing is lost) and „Endgültig
  löschen“ with download of the consent proofs before it, without a waiting period. Deleting works directly from an
  active newsletter; archiving first is not necessary. **Reason:** Lino 20.12.: one way less, the same protection
  through typing the name, checkbox and mail confirmation. When deleting, sends are paused first; if a mail is still
  in flight, the deletion aborts with a message.
- **The first newsletter stays.** It carries sign-in and invitation mails; archiving and deleting are blocked for it.
- **One deletion path:** `removal::wipe_customer` cleans up the same way for „Newsletter löschen“ and the existing
  deletion path; people who were only here go with it.
- **Names:** interface and assistant say „Newsletter“, interfaces and tables are for now still called
  `customers/…`/`mandanten` (renaming runs separately, card f-1a2cc269).

## 2026-12-21 – Mails to readers: system mail and confirmation pages (card 336C5489, build 19)

- **One table, one editor:** „Neuer Abmelde-Link“ and the four pages („Bitte bestätigen“, „Anmeldung bestätigt“,
  „Abgemeldet“, „Link abgelaufen“) are further kinds (`kind`) in `signup_mails`, with the same steps
  (draft, check, apply, back to default, versions). Mails and pages are built in the same mail editor from blocks
  (`mail_blocks`). The page „Anmelde-Mails“ is now called „Mails an Leser“ (`/mails-an-leser`) with the sections
  sign-up, system mails and pages.
- **Pages have no HTML:** they run within the frame of the reader page (sender, colours, legal notice, privacy) under
  a CSP without inline styles. `mail_blocks::render_page` therefore generates HTML with classes only; images load via
  their link. The heading of a page is in the field „Überschrift“ (column `subject`).
- **The check step for pages is the preview** instead of a test mail: the preview shows the real reader page in its
  frame (phone and computer). „Übernehmen“ saves, marks as checked and applies in one step.
- **Mandatory links block:** if the confirmation or unsubscribe link is missing, test mail and apply are blocked; the
  message says what is missing. The server additionally rejects such states.
- **„Bitte bestätigen“ is the page directly after signing up.** If someone chooses several newsletters at once, a
  fixed text applies, because the page then belongs to no single newsletter.
- **New unsubscribe link:** with several newsletters of one customer, the mail takes the text of the first newsletter.
- **„Zur Anmeldung“ on „Link abgelaufen“** points with `{{signup_link}}` to the customer's signup page (absolute
  address). „Sie sind jetzt auch von allen anderen Newslettern abgemeldet“ stays a fixed sentence.
- **Way A (website SDK)** remains untouched: there the customer's website shows its own pages.
- **Migrations** 0047 (signup mails, PR #181) and 0051 (blocks per mail and page, distance to the numbers of the parallel branches) renumbered because of identical numbers on parallel
  branches. `frist_tage` is dropped from `/api/einstellungen`, the pages bring the validity themselves.
- **„Sie sind angemeldet“ without a sentence about the welcome mail:** the welcome mail can be switched off; a fixed
  sentence „Zur Begrüßung haben wir Ihnen eine E-Mail geschickt“ would then be wrong. Whoever wants it writes it into
  the page.
- **Earlier versions also for system mail and pages:** a version keeps its blocks; „Zurückholen“ puts them back into
  the editor. For pages there is no test mail, the hints there only say „Übernehmen“.
- **Switch „Bestätigungs-Mail“** concerns only confirmation and welcome mail; only these carry „geht gerade nicht
  raus“ in the list. System mail and pages remain untouched.
- **Blocks in drafts belong to PR #189.** This branch takes over from the mail editor only interface, blocks and
  preview; the blocks per newsletter draft (migration 0058, saving, test) come with #189 and #214.

## 2026-12-21 – Recipient preview in the draft (card 870B3BA2)

- **One condition for everything:** `versand::audience_condition` decides who receives a draft. Count, preview
  („Geht an N“, „Nicht dabei“), recipient list (`campaign=<Nr>`), assistant (`check_draft`, `contacts`) and approval
  (`recipient_condition`) build on it. The number in the draft is the number of deliveries, no second way.
- **Reasons for „Nicht dabei“** (exactly one per person, in this order): permanently undeliverable, unsubscribed
  (person or this newsletter), sign-up unconfirmed, otherwise „Newsletter nicht abonniert“ (with tags: „Tag nur von
  Hand gesetzt“). With tags only people with the tags count; without a tag all people of the customer. **Reason:** one
  reason per person, so that the numbers together give the set of those not included.
- **List:** the filters `campaign` and `campaign_part=included|excluded` apply in list, CSV, bulk actions and
  assistant. An already approved send shows who received a mail (deliveries), not today's selection.
  Whoever may read drafts but no recipients sees number and reasons, but no link and no list.
- **„Liste ansehen“ saves first** (`autosave.flush`), so that the list matches the selection on the screen.
- **`check_draft`** additionally names number, reasons and a sample of five addresses (only with read permission for
  recipients); the spam estimate stays unchanged in the same result.

## 2026-12-21 – Three buckets for the tags in the draft (card 120147AB)

- **Buckets as on „Empfänger“:** „Muss alle haben“ (`all`), „Muss mindestens einen haben“ (`any`), „Darf keinen
  haben“ (`none`). `campaign_tags.bucket` (migration 0054) holds the bucket; "or" becomes "at least one", "and" becomes
  "all", without change of meaning. **Reason:** concept 8, question 2; the rule is stated once in
  `versand::audience_condition`.
- **Old storage stays valid:** a tag in the bucket "at least one" is still only in `campaigns.tag_id`, several or
  other buckets in `campaign_tags` with `tag_id = 0`. The draft's fingerprint (`fingerprint`) writes choices that the
  old columns could express as before; already tested drafts stay tested. **Way back:** an older image reads "none of
  these" as "or"; check drafts with this bucket before a downgrade.
- **Only "none of these":** all subscribers, except whoever carries one of these tags. Whoever carries it does not
  belong to the selection and therefore does not show up under „Nicht dabei“ either.
- **Interfaces:** `tags_all`, `tags_any`, `tags_none` (administration and assistant); `tags` with `tag_match` still
  applies and becomes "at least one" or "all". Both together is rejected. The sentences („mit dem Tag …, ohne den Tag
  …“) come from the server (`audience_sentence`, `tags_label`), the interface builds none of its own.
- **„Austragen“** removes only tags from the first two buckets (`campaign_tags.bucket <> 'none'`); whoever carries an
  excluded tag does not receive the mail and has nothing to remove there.
- **Selection in the draft:** checkbox per tag as before; a selected tag has below it a select field with the bucket
  (start: „Muss mindestens einen haben“). A tag is in exactly one bucket.

## 2026-12-20 – Rule test for changing actions, sign-ins in the audit log (card 5F5BE8B7)

- **Rule:** the route test (`jede_route_genau_ein_recht`) counts the audit log lines for every changing customer route:
  one line, unless the route changes nothing (preview) or its action hangs on a test of its own that names it
  (`OHNE_AENDERUNG_HIER`). A new changing route without a line is thus noticed immediately.
- **Sign-ins** are an own area „Anmeldungen“ in the catalogue: signed in (with device), signed out, device signed out,
  all others signed out, sign-in failed (with way: passkey, password, code, confirmation). One line per customer of
  the person.
- **No address of the visitor** in the audit log, not in the details either. **Unknown addresses** and unknown
  passkeys write nothing: they belong to no customer, and an attacker could otherwise fill the audit log.
- **Failed attempts** run under the actor „Nicht angemeldet“ (`actor = visitor`), with the person as object, not as
  actor: they did not sign in.
- **Open:** sign-ins of the assistant (OAuth way) and re-confirmation do not yet write a line.

## 2026-12-21 – Addendum from the acceptance: archive/delete newsletters (card 2599BBF6)

- **Decision:** on the page, in its messages and in the titles of the tools for creating, renaming, archiving and
  deleting, only „Newsletter“ is used. The names `customer_*`, `/customers/…` and the table `mandanten` stay
  (renaming the names in the code belongs to the renaming card). For an already archived newsletter „Stilllegen“ is
  dropped in the delete window. „Endgültig löschen“ stays blocked while mails are in flight (browser test with a
  delivery in the state "sending"). The concept `docs/konzept/customers-users.md` is now on `main`, the PDF only on the
  card (8.5 MB). „Von allen Geräten abmelden“ stays visible for people „noch nicht eingerichtet“ (nit of the acceptance, not
  implemented): the message afterwards is harmless, hiding it would have touched the flow in `e2e/assign.mjs` and the
  rules per state of the person.
- **Reason:** acceptance f-d6236b55 (findings 1–4, 7).

## 2026-12-21 – History on the object, table, retention (card 2B753129)

- **View history:** one component (`ObjectHistory.svelte`) shows „Zuletzt geändert von … · Verlauf ansehen“ on draft,
  recipient, person, tag, form and mail server, only with the permission for the audit log. The link is the audit log
  with an object filter and „Zurück“ to the origin (only addresses in the own path).
- **Table:** only via the interface (`GET …/audit-log/export`, CSV with semicolon), with the same filters and the same
  permission, at most 50,000 rows, no recipient addresses, cells starting with `=`, `+`, `-`, `@` get a leading
  apostrophe.
- **Retention:** two years. Instead of an own nightly job, the cleanup runs once per 24 hours in the existing
  background loop of sending (`audit::purge`, batches of 5000).
- **Test of the retention** as a database test (731 days old is deleted, 729 stays): the loop cannot be triggered in
  the E2E process.

## 2026-12-20 – Recipient filter after the acceptance (57365F12)

- **Decision:** „Unzustellbar“ is chosen only under „Status“. The type „Zustellbarkeit“ is no longer in the selection;
  `deliverable` stays for old links and the assistant, a chip with „×“ continues to show it. **Reason:** two places
  for the same word; users did not see whether they meant the same.
- **Decision:** the chip in the bar reads like the sentence („Tags: A und (B oder C), ohne D“). For „keine Treffer“, each
  restriction states how many there would be without it, with a button to remove it. **Reason:** concept 8
  (images 8.1 and 8.3).
- **Decision:** after choosing or removing a tag, the focus stays in the same bucket; on a computer the window sits at
  the top and no longer jumps when the suggestion list opens. **Reason:** otherwise the next tag silently ended up in
  the bucket „Muss alle haben“.

## 2026-12-20 – Edit later: rework after the acceptance (card D3F4F627)

- **Decision:** the button on a permission group is called „Ändern“, the window „Gruppe ändern“. **Reason:** the window
  changes name and description; „Umbenennen“ promised less than the button does. For the name of the newsletter
  „Umbenennen“ stays, there it is only about the name.
- **Decision:** the assistant gets no new tools; `entwurf_speichern`, `test_mail_senden`, `fortsetzen` with
  `release_code` and `draft_copy` are now proven by end-to-end tests (`tests/e2e_teile/editability.rs`).
- **Open, not in this card:** contact groups can only be changed via the assistant, not in the interface (card
  BD23868F).

## 2026-12-20 – Signup mails per newsletter (card DD603CB1)

- **Only one level:** confirmation and welcome mail exist per newsletter, not per tag (Lino 20.12., question 8).
  Tags never trigger a mail of their own; sign-ups via tags get the fixed default confirmation. The old tag columns
  `mail_betreff`/`mail_text` stay in the database for the way back, but are no longer read.
- **Draft → test mail → apply:** a change only applies once a test mail was sent with exactly this state and then
  „Übernehmen“ was pressed. Every applied version is kept as a version.
- **Fixed parts** (confirmation link, unsubscribe link, footer with sender, legal notice and privacy) cannot be
  removed. Legal notice and privacy are now also in the footer of every newsletter.
- **Links in test mails** point to the system address (`/test-mail`), never to the customer's address: they sign up
  nobody and work even if the customer has an own domain.
- **Plain page „Anmelde-Mails“** with text fields until the draft editor (A/B) is on `main`; then only the text field
  is swapped. The form dialog no longer links to an own mail editor.
- **Earlier versions** (acceptance 21.12.): „Übernehmen“ and „Zurück auf Standard“ file the previous own version
  under „Frühere Fassungen“, „Zurück auf Standard“ and „Zurückholen“ also an open change; at most 30 per mail.
  „Zurückholen“ puts a version into the editor as a change; readers only get it after test mail and „Übernehmen“. The
  same in the assistant (`signup_mail_read` lists the versions, `signup_mail_restore`).
- **Changed at the same time:** when saving, the editor sends the loaded state along. If someone else has saved in the
  meantime, the page asks „Neu laden“ or „Meine Fassung behalten“; without a state (assistant) it is saved.
- **Hints in the editor:** if legal notice or privacy policy are missing in the settings, the editor says what is
  missing in the footer. If the newsletter's confirmation mail is off, it says there and in the list „geht gerade
  nicht raus“. The switch „Bestätigungs-Mail“ in the settings links to the text of the mail.
- **Help texts without placeholder codes:** messages name the confirmation link and the other placeholders by name;
  only the example for the HTML version shows the code, because there it belongs literally into the link.

## 2026-12-21 – Convert a foreign mail into blocks (card 06C0B994, build 12)

- **Check per block:** a recognised block (heading, text, image, button, divider) is only taken if it shows the same
  visible words and the same links as its place in the mail and is valid as a block; otherwise the place stays
  unchanged as an „HTML-Stück“ (new block `html`). Reason: "nothing gets lost" from the concept; Mailchimp
  placeholders such as `*|UNSUB|*`, asterisks in the text or unknown entity names would otherwise silently look
  different.
- **What stays an HTML piece:** columns side by side, numbered lists, hidden parts (preview text), images that do not
  come from „Medien“. Reason: there is (still) no block for these that shows the same; loading an image from a foreign
  address into „Medien“ would mean fetching foreign addresses (see the rule on `NEWSLETTER_FOTO_QUELLEN`).
- **Alignment:** a table starts on the left, no matter what the cell around it says. Reason: this is how mail programs
  show Mailchimp templates (the outer cell is centred, the texts inside are not).
- **Saving:** converting saves only the HTML built from the blocks and the blocks; subject and text version stay, the
  text version still counts as self-written. Reason: converting should change nothing silently; the text version can
  afterwards be set to "automatic" by oneself.
- **One way to save:** in the administration `mail-blocks/convert` only delivers before/after; „Übernehmen“ puts the
  blocks into the mail editor, which saves them like every change (automatically, with undo). Only the assistant saves
  directly (`draft_convert_blocks` with `execute`). Reason: no second save path besides the editor's; this way
  converting also works in other places of the editor (system mails, confirmation pages).
- **One HTML reader:** `src/html_read.rs` (pulled out of the spam estimate, extended by a tree with source positions)
  instead of a new dependency. Reason: no second solution; converting needs the source positions to take over HTML
  pieces character for character.
- **The inserted mail is kept as an earlier version:** if a mail without blocks becomes one with blocks (or the other
  way round), saving always keeps the state before it, even if the same person saved less than 2 minutes ago; the
  assistant keeps it before `execute` as well. Reason: „Rückgängig“ in the editor only applies until the reload; under
  „Frühere Fassungen“ the inserted mail comes back later too.
- **Comparison on the phone:** if the frame is narrower than 640 px, it shows the whole mail, scaled down to its width,
  instead of cutting it off on the right. Reason: foreign templates often have fixed column widths; in the comparison one
  should see the whole mail. The test mail itself stays as the template builds it.
- **Images of an inserted mail in the editor:** the administration page also allows images from https addresses
  (otherwise its policy applies unchanged; public pages stay with own images). Reason: after „Übernehmen“ the images
  of the foreign mail looked broken in the block editor although they are preserved in the mail; the preview had always
  shown them. Scripts, styles and fetches stay restricted to the own address.
- **Afterwards in the design of the block editor (Lino, 21.12.):** texts and links stay the same; the appearance may
  deviate slightly, because font, spacing and the white box come from the block editor. No adjustment to the old design.
  The dialog says so and names the way back („Rückgängig“, „Frühere Fassungen“).
- **Images of foreign mails stay in the HTML piece:** the program fetches no foreign addresses to check images (the
  exception for `NEWSLETTER_FOTO_QUELLEN` stays as it is). The dialog says that images stay in the HTML piece and can
  be seen in the editor.
- **Note under „Text ändern“:** since build 5 is on `main`, inserted mails open in „Text ändern“; the note „In Bausteine umwandeln …“ is there. It does not appear a second time under „HTML“.

## 2026-12-21 – „Text ändern“ directly in the mail (card 51A9F673, build 5)

- **Only text places and link targets change, the rest stays byte for byte:** the server reads the mail once into
  places (text between tags, without head, styles, scripts and comments; `href` of links) and rewrites only these
  ranges, escaped (`src/text_edit.rs`). This way it works with any HTML, including from Mailchimp. Typed-in HTML
  appears as text; link targets only `https://`, `http://`, `mailto:` or `tel:`.
- **The mail runs in the frame without scripts, the administration only reads along:** the marked mail comes like the
  preview from `vorschauen` (only for the person who opened it), but without `sandbox` in the policy and in the frame
  with `allow-same-origin`, so that the page can read what is typed. Scripts stay off (no `allow-scripts`,
  `default-src 'none'`). An ordinary preview is never served as editable (marker at the start).
- **Computing instead of saving:** opening and applying save nothing; the page saves the result like any other
  change (automatic saving with version check, then a new test mail). No second save path.
- **The text version follows along if the place appears there literally** (whitespace counts as one space), otherwise
  the page names it. The same applies to the assistant (`draft_text_replace`).
- **Assistant:** `draft_text_replace` names the place with its words; ambiguous or missing places are rejected, a place
  does not span highlighting or links. `draft_read` comes from the block editor (card 7B5355B7) and is not built twice.
- **Places with names (acceptance):** for HTML without blocks `draft_read` returns `places` with names (`t0`, … for
  texts, `l0`, … for link targets, in the order of the mail and with the same counting as the markers of the
  administration). `draft_text_replace` also takes `place` instead of `old`; this way the assistant changes exactly one
  of two identical places (for example „Mehr erfahren“ twice). A name only applies to the version just read; read again
  after a change.
- **Locked keys say why (acceptance):** Enter, bold and italic do nothing in the frame; above it the reason then
  appears (`role="status"`) until typing continues: „Fett und Kursiv gehen unter „HTML““ or „Ein Text bleibt ein
  Absatz“. No bar with bold and italic (concept 6.2): Lino decided on 21.12. that the lock with a note stays
  („Fett und Kursiv gehen unter HTML“), so that foreign mails stay the same character for character. The note is also
  in the text above the mail, not only after a key press. The note on the text version calls it by its name and leads
  there with „Zur Textfassung“ (in „Versand“ from 1280 px, otherwise below the mail).
- **No switcher of its own:** „Text ändern“ is the slot `textEdit` in the block editor's mail editor; build 5 only goes
  to `main` after it (Brain 21.12.). Reason: every feature exists only once.
- **Not for mails made of blocks:** the block editor rebuilds their HTML before sending; a change in the HTML would be
  lost in that. The page therefore offers „Text ändern“ only for mails with their own HTML, and `draft_text_replace`
  rejects block mails (texts in them are changed by `entwurf_speichern` with `blocks`).
- **`contenteditable="true"` instead of `"plaintext-only"`:** with `plaintext-only` Chromium shows line breaks and
  indentations from the source, the mail would look different while editing than on receipt. The page blocks bold,
  italic and pasted formatting; pasting and dragging bring only the text. Only the text is read anyway.
- **The frame is as high as the mail:** no empty area below it and no second scrollbar, also on the phone; after input
  and at a different width it is measured again.

## 2026-12-21 – Delete recipients, block as a check value (card 0DF14C52)

- **One deletion path:** `removal::delete_contacts` for list, recipient page and assistant (`contact_delete`). Without
  confirmation nothing happens (interface: dialog with count; assistant: dry run, then `confirm`). Gone are
  contact, subscriptions, tags, groups, history, proofs, open confirmations and pre-registrations of the same address.
  Reports keep deliveries without a person and without error text (it often names the address); deliveries never sent
  go too. Audit log entries about the person lose their reference, the new entry names only the count. **Reason:**
  deletion requests under GDPR; the numbers of old sends stay consistent.
- **Permission `kontakte.loeschen`** per newsletter, for existing customers for groups with `gruppen.verwalten`, not for
  „Adresspflege“. Whoever is also signed up to a newsletter without this permission stays and is named; likewise
  whoever is just receiving a mail. **Reason:** deleting affects all newsletters of the customer and cannot be undone.
- **Block only as SHA-256 of „Kunde:Adresse“** (default off), a separate list per customer. It applies at sign-up
  (reply as always, no mail), pre-registration, import („übersprungen“) and assigning (preview names it). Lifting it
  only deliberately with „Empfänger hinzufügen“ by someone who may delete, only after the question about the mail.
  **Reason:** card ("never silently released again", „nie still wieder freigegeben“); an own screen for blocks would be
  a second place for the same thing.
- **No passkey step** as for customers or installation: the dialog with count is enough, as when deleting drafts.
  **Reason:** the card demands a confirmation prompt with count; unsubscribing today also works without one.
- **After the acceptance (Needs changes):** the block also checks „Adresse ändern“ and the confirmation link of an
  address change; a common check step `block_gate` for adding and changing an address. Deleting by filter sends the
  number named in the dialog along (`count`); if more match, nothing is deleted. „Löschen“ is the emphasised action on
  the person's page, „Empfänger abmelden“ outlined: the final weighs more than the reversible.
- **Notes** (card f-52a053f2) hang on the contact and go along on deletion once they exist (foreign key with
  `ON DELETE CASCADE`); the test `deleting_a_recipient_leaves_no_personal_trace…` finds every new column with the
  address or `contact_id`.

## 2026-12-21 – Transition paths of the .env takeover removed, update only from v0.12.0 (card 6126F783)

- **Decided (Lino, 20.12. 22:41, question 2225BCA8):** "Yes, all are up to date – clean up" („Ja, alle sind aktuell –
  aufräumen.“). The one-time takeover of the old `.env` values into the database is gone: texts, colour, consent
  version, feedback, test addresses, mail server, website key and switches of the installation. The program no longer
  reads these variables (no warning, no abort on an invalid value). Only administration and database apply now.
- **Minimum version proven:** the takeover code has been in the program since v0.3.0 (`git log -S`, `git tag --contains`), the warning
  „steht noch in der Umgebung“ since v0.12.0. Published are v0.1.0 to v0.16.0; the deploy states on the branch `deploy`
  (deploy-0.13.0, deploy-0.14.0) are above that. **The supported starting state is v0.12.0**; older installations go
  to v0.16.0 first. The agent could not check the state of the servers itself (no access), Lino confirmed it.
- **No lock in `update.sh`:** the minimum version is stated in README, operations manual, deploy guide and
  CHANGELOG. **Rejected:** a check in the script, it would maintain a second place with the version number.
- **The marker columns stay** (`mandanten.env_uebernommen`, `angaben_uebernommen`, `website_uebernommen`,
  `newsletters.env_uebernommen`, row `env_uebernommen` in `einstellungen`). **Reason:** the way back to the previous
  version still reads them; a later version removes them with its own migration.
- **The key rotation stays** (`NEWSLETTER_ENCRYPTION_KEY_OLD`, `stack.schluessel-alt.yaml`): it is a feature, not a
  transition path. `DATABASE_URL(_FILE)` stays for development and tests; only the Swarm remnant `DATABASE_URL_SECRET`
  is gone.
- **A fresh installation** does not need the takeover: the reconciliation after the migration creates newsletter 1, the
  mail server is created in the administration.
- **Test setup:** tests and image scripts that previously set environment variables now set up the database via
  `newsletter e2e-seed` (module `e2e_seed`, only in the build with feature `e2e`, never in the shipped program). It
  calls the same functions as the administration. The Rust E2E setup (`start_with`) continues to translate the old names
  in the list of extra values, so that existing tests and open branches run unchanged. Smoke and Swarm smoke enter the
  mail server via SQL, because the shipped image does not have the subcommand.
- **`make update-probe`** now starts at the published image v0.12.0 (previously the oldest state with takeover).

## 2026-12-21 – Recipient filter: „keine Treffer“ after the second acceptance (57365F12)

- **Decision:** every suggestion at „keine Treffer“ is counted in advance and only offered if it brings back at least one
  recipient; the number is in the sentence before it. The bucket "at least one" is never merged with "must have all":
  „Ein passender Tag reicht“ exists only if this bucket is empty. **Reason:** finding 1 of the acceptance
  f-5141819a: the suggestion named the wrong cause, ended at 0 again and overturned the person's condition.
  **Rejected:** a fixed explanation „Kein Empfänger hat alle Tags“ without counting, it was wrong when the status was
  the cause.
- **Decision:** „Suche und Filter zurücksetzen“ is only shown if at least two restrictions are active; with one there
  is only its button. **Reason:** finding 3: two buttons with the same effect. The sentence under the bar and the chip
  both stay, because the card demands both (finding 6, question to Lino).
- **Decision (third acceptance, f-fdc5cc99):** „Keine Treffer“ names the cause again, this time from the counted steps
  instead of from a fixed text: if the mandatory tags alone have 0 matches, it says „Niemand hat „A“ und „B“
  zugleich.“; otherwise it names the restrictions whose removal brings back recipients („Der Filter „Status“ schließt
  alle aus, die die übrigen Filter durchlassen.“ or „Die Filter „Tags“ und „Status“ passen nicht zusammen.“). Steps with
  the same recipients appear once (the first stays). **Main action:** for tags without a common person „Ein passender
  Tag reicht“, otherwise the step with the most recipients; without a step, the reset. The reset is otherwise a quiet
  link and is called „Alle Filter zurücksetzen“ without a search. **Reason:** findings 1–3 of the acceptance
  f-fdc5cc99.
- **Decision:** in the tag selection, Escape first closes the open suggestion list, a second Escape the window.
  Old links with `deliverable` show „Zustellbarkeit: zustellbar/unzustellbar“.

## 2026-12-21 – Mails to readers: rework after the acceptance (card 336C5489)

- **„Text ändern“ (B1):** the mode comes with #203 (build 5) for drafts and is connected for mails and pages to readers
  as soon as #203 is merged. Until then the dialog „In HTML umwandeln?“ names only the ways the page really offers;
  „Text ändern“ is only there if the editor has it.
- **Text version (B2):** the note under „Textfassung“ says per mail what really happens: confirmation mail and
  „Neuer Abmelde-Link“ need their link in the text themselves, only the welcome mail gets the unsubscribe link added at
  the bottom.
- **One switcher (B3):** phone/computer is only in the editor's bar and applies to the canvas and the preview of the
  page. The preview is as high as the page (B8), instead of a fixed window.
- **Title of the page (B4):** the title is on the canvas where readers see it, and is called „Titel der Seite“;
  „Überschrift“ remains the block. List, notes, error message and MCP also say „Titel“.

## 2026-12-21 – Save a draft as a template (card 40418E4C)
- **Templates belong to a newsletter** (`mail_templates`, name unique per newsletter, deleting the newsletter or
  customer takes them along). A template has blocks (or inserted HTML) and text, a subject as a suggestion, but
  no recipients and no send state.
- **Creating only in one place:** „Als Vorlage speichern“ in the draft; „Aus Vorlage“ only under „Entwürfe“. The menu item
  „Vorlagen“ manages (view, rename, delete), it creates nothing: no second way.
- **Permissions:** viewing with „Versand ansehen“, everything else with „Versand bearbeiten“, per newsletter within the
  person's scope. Audit log: `template.save`, `template.rename`, `template.delete`, `template.use`.
- **Blocks are saved with the draft** (`campaigns.blocks`, `text_manual`), the same via interface and assistant;
  „Entwurf kopieren“ takes them along. The draft with blocks shows the preview in the editor itself, not in a second
  column.
- **The canvas of the blocks** sets the `style` specifications of the mail HTML after insertion via the CSSOM, because
  the administration's content policy (`style-src 'self'`) would otherwise ignore them. The policy stays strict.
- **Migrations** 0049 (blocks on the draft) and 0050 (templates).

## 2026-12-20 – Form without tag, origin per sign-up, one confirmation per newsletter, notes (card 2C527233)

Lino 20.12. 20:10, four wishes. Additions only (migrations 0060–0062), nothing of the concept "Customers to newsletters" anticipated.

- **Form without tag:** `optin_ways.tag_id` may be empty. Such a form signs up to the newsletter (default newsletter
  of the customer, with confirmation mail and consent text „weg-…“ as before). Choice in the dialog: „Kein Tag – nur zum
  Newsletter anmelden“. **Reason:** a form in the footer should only let people subscribe to the newsletter.
- **Origin per sign-up:** new table `contact_entries` (way: form, signup page, website, import, manual;
  name of the form and tag are stored along, so that the history stays readable even after the form is deleted).
  A second form appears as its own line in the history, never as a replacement. The same way, same name and same
  tag within 24 hours count as one sign-up. Existing data is derived in the migration from consent text and source.
  **Rejected:** overwriting the origin in `contacts` (would be lost with the second form).
- **One confirmation per address and newsletter, tags never:** if the address is already confirmed (newsletter
  subscribed or a confirmed, not withdrawn sign-up), the tag is set immediately, without confirmation (whoever is a
  subscriber gets the info mail „Sie sind bereits angemeldet“, see the decision on forms with tag of 21.12.). If a
  confirmation is already running (open tag request or waiting newsletter sign-up), the new request is stored silently
  and confirmed with the same click. Repeating for the same tag after 15 minutes stays, as does the protection mail
  after withdrawing a tag.
  **Superseded** by the decision "tags never have a confirmation of their own" (21.12., follow-up demand of the
  acceptance): there is no tag confirmation any more, so also no "corner case" with two mails.
- **Notes:** `contacts.note` (at most 2000 characters), in the interface on the address page, in the assistant via
  `contact` (read) and `contact_note_save` (permission „Kontakte ändern“); every change is in the audit log. The person
  never sees the note.

## 2026-12-20 – Turnstile: Site Key and Secret Key belong to the form (card 2C527233, addendum)

Lino 20.12.: "Why is this not per form? The sitekey is per form too. And the naming should be adapted to
Cloudflare's." („Warum ist das nicht pro Formular? Der Sitekey ist doch auch pro Formular. Und die Benamung soll an die
von Cloudflare angepasst werden.“)

- **Secret Key per form** (`optin_ways.turnstile_secret`, migration 0066, encrypted, never shown; leaving it
  empty = unchanged). It is in the form dialog directly below the Site Key. The field „Turnstile-Geheimnis“ in the
  settings is dropped. **Reason:** a widget in Cloudflare has exactly one pair of Site Key and Secret Key; every feature
  exists only once.
- **Migration:** a value previously stored for the customer is copied into every form with Turnstile (same
  key for encryption, the value stays unchanged). Forms without Turnstile get none.
- **Check:** the form checks with its own Secret Key. If Turnstile is on and no Secret Key is stored,
  the form cannot be saved („Für die Sicherheitsprüfung fehlt der Secret Key von Cloudflare Turnstile.“).
- **Names as in Cloudflare:** „Site Key“ and „Secret Key“ in interface, notes, MCP (`turnstile_site_key`,
  `turnstile_secret_key`) and docs; the note says where the value is (Turnstile, widget).
- **Assigning to another customer:** the Secret Key moves with the form; the earlier block "target has no key yet" is
  dropped.
- **Earlier PHP calls** `subscribe`/`preregister` without a form stay with the earlier customer key (from
  `NEWSLETTER_TURNSTILE_SECRET` or the migration, no longer changeable in the interface; „Anbindung entfernen“ deletes it too).
  With the new parameter `form` (identifier of the form) they check with its Secret Key; `submitForm` always does this.
  **Open for Lino:** should the customer key be dropped entirely after a transition period?

## 2026-12-20 – Publish a form without a test, snippets with fixed classes (cards 9DF81BF3, 26BE8AB0)

Lino 20.12.: "would be nice if the laborious form test could be skipped" („wäre schön wenn man den aufwändigen
Formulartest überspringen könnte“); "And without my classes? And the inputs should be placeholders. Is there a good
reason for the labels?" („Und ohne meine Klassen? Und die Inputs sollen als Placeholder. Gibt es einen guten Grund für
die Labels?“)

- **Publishing without a test:** `way_publish` no longer requires the test entry. The button „Freischalten“ on the form
  asks briefly („Sie haben dieses Formular noch nicht getestet. Nach dem Freischalten kann sich jeder über das Formular eintragen …“); the test stays a voluntary way before it
  („Erst testen“). When creating, „Sofort für alle freischalten“ is preselected (interface); in the assistant and in the
  API the default stays the test, unless `publish` is set. **Reason:** the test is an offer, not a duty.
- **Snippets:** email field with placeholder and `aria-label` instead of a visible label; the consent stays visible
  text in the label around the checkbox (the script reads the text from it). Fixed classes `nl-form`, `nl-email`,
  `nl-consent`, `nl-turnstile`, `nl-submit`, `nl-status`; no CSS. The honeypot field is `hidden` and hidden by inline
  style. No IDs on the fields, so that several forms on one page do not collide.
- **Loading Turnstile:** `api.js?render=explicit` is loaded only once per page, and only on the first focus in the
  form; the widget appears only when needed (`interaction-only`). **Reason:** three forms on one page loaded
  the script three times and three widgets before anyone did anything.
- **Mails to the confirmed:** *superseded* (21.12.): a tag never has a confirmation of its own, not even when assigned
  by staff (see below).

## 2026-12-21 – Signing up via a form with a tag signs up to the newsletter (HITL 20.12. 21:42, error in the existing system)
- **Decision:** whoever signs up via a form with a tag and confirms (or, with the confirmation mail switched off, is
  entered immediately) is a subscriber of the newsletter and has the tag. A person who was previously only
  pre-registered (status „ohne“) thereby becomes a subscriber; the consent of the sign-up (`tag_anmeldungen`) is the
  proof. Whoever unsubscribed, is cleaned or still unconfirmed is not signed up again by this. **Reason:** tag people
  are not a separate group beside the subscribers (HITL 19:06, 19:18, 20:10); the interface showed them as
  „kein Newsletter“.
- **Who receives a send:** only subscribers who have the chosen tags (`reached` in `src/versand.rs`). The
  earlier special way "own sign-up without subscription" is dropped; the send run also checks the subscription before
  every mail. Whoever unsubscribes from the newsletter gets no more sends, not even to a tag.
- **Removing oneself from a tag mail** still takes away the tags of the mail and keeps the subscription; for subscribers
  manually set tags of the mail also belong to it (that was already so for subscribers).
- **Migration 0062:** whoever entered and confirmed a tag via a form (or entered it without a confirmation
  mail), did not withdraw the entry and is still „ohne“ becomes a subscriber (subscription of the default newsletter,
  proof from the entry, `ohne_bestaetigung` if without mail). Not touched: unconfirmed, unsubscribed, cleaned,
  assigned by staff (`staff`), withdrawn. **Number** of affected addresses per installation:
  `SELECT COUNT(DISTINCT c.id) FROM contacts c JOIN tag_anmeldungen a ON a.contact_id = c.id JOIN contact_tags ct ON
  ct.contact_id = c.id AND ct.tag_id = a.tag_id WHERE c.status = 'ohne' AND a.einwilligung_version <> 'staff' AND
  a.widerrufen_at IS NULL AND (a.confirmed_at IS NOT NULL OR a.ohne_bestaetigung = 1)` (countable before the update).

## 2026-12-21 – Upper limits for the import, dependencies checked in CI (cards 2C111D10, 01999C36)

- **Decision:** an import takes at most 400,000 rows (all files together), a ZIP unpacked at most 50 MB in total
  (previously only per file). The administration reads the files alongside the other requests
  (`spawn_blocking`). **Reason:** a single import must not stop the service for everyone and must not fill up the
  memory; real mailing lists are far below that.
- **Decision:** `cargo audit` runs in the CI run `test`; RUSTSEC-2026-0459 is exempted because the
  SQLite driver is only in `Cargo.lock` and is not built. **Reason:** this way known vulnerabilities show up at the
  next pull request.
- **Decision:** Dependabot alerts and security updates are additionally active in GitHub. **Reason:**
  vulnerable dependencies should also show up between pull requests and automatically get a fix PR.

## 2026-12-21 – Lists: whole entry grey on hover, short sideways page transitions (card FCE7E435)

- **Decision:** Every list entry carries the shared class `list-row` (`verwaltung.css`): the whole entry, tick area and
  rounded corners included, turns grey (`--muted`) under the pointer, with a 150 ms fade. Only on devices that can hover.
  The link inside an entry has no background of its own any more (that was the grey box that left out the tick area).
  Used by: Entwürfe, Versände, Empfänger (table row and phone card), Tags, Mails an Leser, Medien.
- **Decision:** Page changes use View Transitions (`navigation-transition.ts`, called from `geheZu` and `popstate`):
  only the content slides, 28 px sideways, old page out in 120 ms, new page in in 200 ms. Redirects (`ersetzen`) and
  query-only changes do not animate. With `prefers-reduced-motion` or without browser support the page just changes.
  A browser swipe-back (`hasUAVisualTransition`) is left to the browser.
- **Why the name is set only while sliding:** `view-transition-name` makes a stacking context; permanently on `.app-main`
  it would trap the fullscreen draft and the selection bar below the top bar.
- **Overview of the transitions:**

  | Where | Direction |
  | --- | --- |
  | Open an entry of any list (draft, mailing, recipient, image, mail to readers) | from the right |
  | Back (button or browser) to the list | from the left |
  | Menu entry further down than the current one | from the right |
  | Menu entry further up | from the left |
  | Same page, other filter or tab with only a query change | none |
  | Redirects, saving into the new address | none |
  | Reduced motion | none |
- **Overview for Lino (German):**

  | Where | How the new page comes in |
  | --- | --- |
  | Open an entry in a list (draft, send, recipient, image, mail to readers) | slides in from the right |
  | Back to the list (button or browser) | slides in from the left |
  | Menu item further down than the current one | from the right |
  | Menu item further up | from the left |
  | Same page, only another filter | no movement |
  | Automatic redirects | no movement |
  | „Bewegung reduzieren“ in the system | no movement |
- **Aborted transitions:** if the browser gives up a transition („aborted because of timeout in DOM update“), the page
  still changes exactly once and the error is not reported (`withSlide`). Before, it arrived as an uncaught
  page error and made the CI of `main` red at times (acceptance f-4df4eaef).
- **All lists:** `list-row` also applies to templates, forms, people, mail servers, newsletters, tag cards and the
  audit log, so that the lists look the same everywhere.
- **Test:** `e2e/draft-selection.mjs` (hover on text and tick area, directions, reduced motion).

## 2026-12-21 – Block editor after the acceptance: „Zwei Spalten“, „Text ändern“ in block mails as a follow-up card (card 7B5355B7)

- **Decision:** the block „Zwei Spalten (Bild und Text)“ from the concept is added (`columns`: image from
  „Medien“, via link or embedded, text beside it, image left or right). In the mail these are two table cells
  of 50 % each, on reader pages two columns that stack on narrow screens. **Reason:** the
  concept names eight blocks for the start; the acceptance missed the eighth.
- **Decision (provisional, until Lino sees it):** „Text ändern“ directly in a mail made of blocks does not come with
  card 7B5355B7, but with the follow-up card BDCDE5EA (related: 106CCA0B for „Mails an Leser“). Until then text is
  changed in the settings of the block. **Reason:** editing in the mail has to write bold, italic, link and list back
  into the block; that is a feature of its own. Confirmed by the Brain on 21.12. (finding B2 of the acceptance).
- **Decision:** after clicking a block, its settings are at the top of the left column, and the view brings them into
  the picture; mail and tool column stay in place while scrolling on a computer. **Reason:** on a computer
  (1280 × 800) the settings lay below the window, on the phone above it (finding B1).

## 2026-12-21 – Mail limit per customer and sender address (card A1CBBC55)

- **Decision:** 200 per customer and 30 per sender address (IPv6 per /64) per hour, counted in memory.
  The two counters are charged together. Above the limit there is a visible notice.
- **Reason:** one customer or one source should not silently slow down the sign-ups of other customers.

## 2026-12-21 – Immediate sign-up only with a security check (card 95C253B5)

- **Decision:** switching off the confirmation mail remains possible. Hosted signup pages and
  HTML forms need in this case a passed check of the existing Torwache module
  (card C613767C). For the PHP connection the existing Turnstile check remains usable as an alternative.
  If the check is missing, the sign-up is visibly rejected. The assistant asks before switching off.
- **Reason:** without a confirmation mail the address is entered immediately. The existing check prevents
  automated entries and needs no second configuration for the same page.

## 2026-12-21 – Mails and pages to readers in a customer's design: data only, no code (card 4921AD02)

- **Decision:** a customer design for system mails and confirmation pages is created only through the existing ways
  (`signup_mail_save` as an open change, test mail or preview, `signup_mail_publish` only after a yes). Mails
  get an own HTML version, pages only blocks; colour and frame of the pages come from the accent colour.
  No second mechanism for customer designs.
- **Logo:** if image takeover (`NEWSLETTER_FOTO_QUELLEN`) is not set up, the HTML version shows the logo via
  an `https://` link to the customer's website (like photos in the first send, entry 4.12.). On pages
  a logo appears only from „Medien“, because their policy blocks foreign images.
- **Sender name:** `{{customer}}` is the sender name of the mail server. If several newsletters share a
  mail server, the name of the newsletter is therefore written out in the text; the program still sets the footer with
  the sender name.
- **Colour (Lino 21.12., review 6F8341A2):** the accent colour is the main colour of the customer website, not the logo
  colour. If it does not carry white text at 4.5 : 1, the program darkens it for the pages itself (`src/theme.rs`); the
  HTML version of the mails takes the same values (light: the darkened tone with white text, dark: the original tone
  with dark text). What matters in the mail is inline: webmailers rewrite `body` selectors, so that
  rules for the appended footer do not apply there.
- **Reason:** everything customer-specific is configuration (guideline of the repo); the ways for change, check and
  adoption already exist (cards DD603CB1, 336C5489).

## 2026-12-21 – Tags never have a confirmation of their own (follow-up demand of acceptance f-52a053f2, card 2C527233)

Follow-up demand of the acceptance: Lino's wish 3 ("An address should only get one confirmation per newsletter. So no
confirmation for a tag, even if it comes through a second form", „Eine Adresse soll pro Newsletter nur eine Bestätigung
bekommen. Also keine Bestätigung für ein Tag, auch wenn das durch ein zweites Formular kommt“) and the decision of
20.12. 19:18 ("Tags are assigned without their own confirmation, also via form/SDK", „Tags werden ohne eigene
Bestätigung zugewiesen, auch über Formular/SDK“) apply without exception. My earlier version let tag forms and
assignment by staff continue to send their own confirmation mails; this is fixed.

- **Form or API with tag:** if the address is already signed up (confirmed), the tag applies immediately, and the info
  mail „Sie sind bereits angemeldet“ says so (at most one in 24 hours). All others (unknown, still unconfirmed, earlier
  unsubscribed, cleaned) are signed up to the newsletter: **one** mail „Bitte bestätigen Sie Ihre
  Newsletter-Anmeldung“. Until then the tag lies silently as an open request (`tag_anmeldungen.offen`) and is set with
  the same click. If a confirmation is already running (also via a second form), no second one goes out (minimum
  interval per address and newsletter).
- **Switch „Bestätigungs-Mail“ on the tag off:** the person is signed up immediately and gets the tag; whoever
  unsubscribed earlier still confirms by mail.
- **Withdrawn tag:** whoever withdrew the tag themselves (link in a mail) does not get it again via a form and gets no
  mail; only the administration sets it again. **Reason:** anyone could type the address into a form, and
  a click is no longer required for tags.
- **Assignment by staff (interface, assistant):** a tag always applies immediately and never sends a mail. „Mit
  Bestätigungs-Mail“ only exists with the newsletter as target; for a tag the API answers with 422 and the
  sentence that a tag needs no confirmation. The dialog no longer shows a choice for tags, only the note on what is logged.
  For the assistant the default is „ohne Mail“ for the tag, „mit Mail“ for the newsletter.
- **Existing data:** confirmation mails for tags that were in the queue before the rebuild are only discarded when
  sent again. Old links `/vormerkung/bestaetigen` continue to work.
- **Test:** `an_address_gets_one_confirmation_mail_across_forms_and_tags` covers wish 3 across all ways: subscriber with
  tag, waiting newsletter confirmation, unknown address via a tag form, two forms, open tag request plus
  newsletter sign-up, assignment by staff. In addition `assigning_a_tag_never_sends_a_mail_and_never_waits_for_a_click`.
- **Wording:** the sentence „Eintragungen gehen sofort an alle.“ (publishing without a test) is replaced: „Der Testeintrag war
  erfolgreich. Nach dem Freischalten kann sich jeder über das Formular eintragen, überall, wo der Code eingebaut ist.“
- **Address page:** the origin is now only in the „Verlauf“ of the address; the card „Einwilligung“ no longer names it,
  the pre-registrations only show „Eingetragen am …“. The object's history is called „Im Protokoll ansehen“, so that
  not two things are called „Verlauf“.
- **Code in English:** route `/note`, JSON field `note`, audit log key `contact.note`, identifiers in the frontend.
- **Open:** no migration; old tag sign-ups with an open confirmation (`offen = 1`) are confirmed along with the
  address's newsletter click, otherwise they expire after 7 days.

## 2026-12-21 – Form code only with the check that is on (card 58A2A8A5)

Lino (HITL 12:45): "In the code of the opt-in forms there is still something with Turnstile, although I have disabled
Turnstile for it." („Bei den Opt-in-Formularen im Code steht noch was mit Turnstile, obwohl ich Turnstile bei dem
deaktiviert habe.“)

- **Cause:** the code generator (`src/ways.rs`) left remnants without a check: the empty field `turnstile: ""` in the
  script, `$field('cf-turnstile-response')` in the PHP example and the class `nl-turnstile` in the installation note,
  which was the same for every form.
- **Decision:** one place (`Check::of`) decides per form „keine Prüfung“, „Turnstile“ or „Schutz vor automatischen Anmeldungen“; code and note follow it (administration, MCP, PHP example). Without a check none of it is in
  the code. With the protection the field is called `nl-check` (the note calls it so), no Cloudflare script, no
  Cloudflare class, no Site Key. The load function has a neutral name (`window.nlCheck`). **Reason:** Turnstile parts
  only when "on" (card).
- **Addendum from the acceptance (finding B1):** with the protection there is nothing at all left in the code that is
  named after Turnstile (Lino's wording "with Torwache only Torwache parts", „mit Torwache nur Torwache-Teile“). The
  delivered script of the protection additionally offers its interface as `window.nlProtection`; the HTML form sends the
  answer as `check` (the API accepts `check` and `turnstile`), the PHP page puts it into its own field `check`. The core
  (Torwache) stays unchanged. **Reason:** the card demands it literally; possible without touching the core. With
  Turnstile `nl-turnstile`, `window.turnstile` and `cf-turnstile-response` stay (styled pages stay valid).

## 2026-12-21 – Torwache line only on errors, one error element below the button (card 762A1AFE)

Lino (HITL 19:51): switch off the message „Sicherheitsprüfung abgeschlossen“ and show it only on errors; for the
opt-in forms put the error message below the button, so that the length stays the same; if possible only one element.

- **Decision:** the newsletter form and the embed code set the Torwache widget to `status: "screen-reader"`
  (option exists since torwache #35, pin on `657ea25`). Success stays as `aria-live` for screen readers, nothing is
  visible. The widget itself is not changed; the newsletter page mirrors its errors (`retry`, `unavailable`, `blocked`,
  `resubmit`) via MutationObserver into its own message line and switches off its live region in the process (no double
  announcement). **Reason:** the card demands it; a switch in the widget already existed, a second solution there was
  unnecessary.
- **One element:** signup page and embed code have exactly one message line below the submit button (`role="alert"`)
  for field errors, server replies and Torwache errors. The space is firmly reserved (page: `min-h-28` on the phone,
  `sm:min-h-20`; embed code: three lines), the form height does not change. In the embed code the line is
  `role="status"` on success, `role="alert"` on errors.
- **Not implemented:** the switch for the display on the Torwache side (card 93BCF6BA). The default is "only on errors".
- **Cloudflare Turnstile:** unchanged; its own widget brings no status line.
- **Follow-up demand of the acceptance (21.12.):** the message line in the embed code is a `<div class="nl-status">` and
  the field carries `placeholder="Ihre E-Mail"` (Lino's addenda 20:32 and 20:34; `aria-label` stays). The messages
  „Noch nicht gesendet …“ and „bitte noch einmal absenden“ are not errors and do not appear in red; only `retry` and
  `unavailable` go into the line. The field of the check is invisible from the start (inline style in the code), so
  that nothing shifts on the first click; the reserved height of the signup page covers the longest text at 320 px.

## 2026-12-21 – Test mail: note on the approval code depending on the way (CBE35A29)

- **Decision:** from the administration the test mail refers to the field „Code aus der Test-Mail“ (on the draft or
  on the paused newsletter), via the assistant and the command line it stays „im Chat nennen“. **Reason:** in the
  administration there is no chat.
- **Acceptance round 2 (screen reader):** Torwache's own live region is switched off completely (`aria-live="off"`); it
  also said „Noch nicht gesendet“ and „Bitte noch einmal senden“, although the form sends by itself. An own invisible
  region of the page (signup page and embed code) only announces „Sicherheitsprüfung abgeschlossen.“. The test reads all
  live regions that are not switched off.

- **Remains:** with the protection the code still contains `window.turnstile` and the PHP example
  `cf-turnstile-response`: the script of the protection (Torwache) offers the same interface under these names. With
  Turnstile the class `nl-turnstile` stays (styled pages stay valid).

## 2026-12-21 – Menu groups: proposal, answer open (card 9F055689)

- **Proposal:** overview alone, below it „Adressen“, „E-Mails“, „Verwaltung“ (`docs/konzept/menu-groups.md`). Whether
  the groups are fixed or collapsible is for Lino to decide; until then nothing is built.
- **Reason:** Lino 21.12.: from three related entries on, a group. 16 entries do not fit on 1280 × 800.

## 2026-12-22 – Menu groups: fixed groups (variant A, card 9F055689)

- **Decision:** Lino 22.12.: variant A. Overview alone, below it „Adressen“, „E-Mails“, „Verwaltung“ with fixed
  headings, nothing to collapse. A group without a visible entry shows no heading.
- **Reason:** everything stays visible without a click. That one has to scroll further on a laptop (1280 × 800) is
  accepted.
- **Replaces:** "answer open" of 21.12.

## 2026-12-21 – Media: replacing and restoring are one transaction (card C239C2E6)

- **Decision:** `MediaStorage` works on the caller's connection. Replacing and restoring lock the
  row (`SELECT … FOR UPDATE`) and save bytes, details and the discarding of the test mail together; the cleanup
  of previous versions locks what it deletes. A store outside the database cannot roll back and has to
  keep old files until completion.
- **Reason:** with the storage layer (PR #211) these had become separate writes; an abort or a
  second call could destroy a version.
- **Way back:** at startup `bytes`/`previous_bytes` are set anew from the existing bytes (an older image
  does not write them).

## 21.12.2026 – Editor: full screen, save button, version history (card 8F14B715)

- **Full screen belongs to the editor, not the page:** the button „Vollbild“ sits in the toolbar of the mail editor (Esc ends it). It thus applies to drafts, mails and pages to readers; the earlier full screen of the draft view is dropped (no second way). **Reason:** the card demands full screen only for the editor.
- **One save button in the toolbar** (primary, „Speichern“/„Gespeichert“, Ctrl/⌘+S, on the phone fixed at the bottom right). Drafts continue to save by themselves (decision of 18.12. stays); the button saves immediately. New draft: „Entwurf anlegen“, paused send: only by button. The system mail page uses the same button.
- **The HTML field uses the full width;** the preview is below it, in full screen beside it. Pages with an editor have no width limit.
- **One version history for everything:** `VersionHistory.svelte` (list, preview, comparison text + view, „Wiederherstellen“) for drafts and system mails/pages; the own list on the system mail page is dropped. New: `GET versaende/{id}/versions/{version}` and `draft_versions` with `version` for the assistant.

## 2026-12-21 – Signup page switchable per newsletter, name in one place (card AB3A585F)

- **Decision:** the name of a newsletter is maintained only on the page „Newsletter“ (rename); the field in
  the settings and `POST …/newsletter/{id}/name` are dropped (no dead path). `mandanten::umbenennen` renames the
  only list in it along. The assistant keeps `newsletter_aendern`; the page „Newsletter“ is a superadmin matter, whoever
  only has `newsletter.bearbeiten` now renames only in the chat (permission labelled accordingly).
- **Decision:** switch `mandanten.signup_page` (default on), in the settings and via `newsletter_settings_save`
  (with the person's yes). Off = neutral 404 page without a name; `/api/anmelden` 404; opt-in forms, website endpoints,
  confirming and unsubscribing remain. Reader pages and one-click pages leave out references to the signup page. Nothing
  switched over live: default is "on".
- **Decision:** `/` leads to `/verwaltung` (login or overview); on a customer's address it stays at
  `/anmelden`, because there is no administration there.
- **Check "own main signup page per newsletter":** texts, accent colour, legal links and address in emails are
  changeable per newsletter (E2E `signup_page_texts_and_switch_apply_per_newsletter`). The path `/k/<kennung>/anmelden`
  is fixed (links in mails), an own address goes via „Adresse in E-Mails“. No gap open.

## 2026-12-22 – Customers become newsletters: the remaining parts (card 0192E472)

State against origin/main: concept steps 1 (wording, groups), 2 (roles), 3 (move, archive, delete) and the
addendum (form without tag, history, one confirmation, notes) were built. Three points were missing:

- **„Adressgruppe“:** groups of addresses are called so in interface, assistant and audit log. **Reason:** concept,
  "group" now only means the newsletter group.
- **Switch „Bestätigungs-Mail“ on the tag removed.** **Reason:** concept ("is dropped for tags"); every form has the
  switch itself, a second one on the tag would be a duplicate way. **Changes** the entry "Tags never have a
  confirmation of their own" of 21.12. (switch on the tag off). Migration 0076 takes over the tag's value into forms
  without their own setting; the column stays for the way back.
- **`preregister` removed from the PHP library.** The addresses `/api/website/preregister` and `/interesse` stay.
  **Reason:** older copies of the library must never break (E6D09A52); they sign up to the newsletter and confirm by
  mail. Removing them belongs to the cleanup step.
- **Not built:** step 5 (inner list, old tables and database names), according to the concept "only after longer
  operation".
- **The tag window no longer shows an identifier „Für die Website“** (22.12.). **Reason:** the website enters people via
  a form; the identifier is no longer needed there. MCP still names it.

## 2026-12-22 – Sign up unsubscribed addresses again (card 3E487ABA)

- **Decision:** „Wieder anmelden“ (list single and multiple, page of an address, assistant `contact_resubscribe`) has
  one place: `Store::resubscribe` (`src/assignments.rs`). Default is the confirmation mail through the same queue
  as when assigning; until the click nothing changes (ADR 15.12. stays). **Reason:** no second way besides
  assigning.
- **Decision:** „Ohne Bestätigung“ exists only with the own permission `contacts.resubscribe_unconfirmed` (migration
  0068: to the groups that manage groups). The dialog names the consent and the audit log
  (`kontakt.wieder_anmelden_ohne_bestaetigung`). Whoever never confirmed the address themselves is skipped.
- **Changes the decision of 19.12.** ("only the person themselves can lift an unsubscribe", tags): Lino's wish of
  21.12. (HITL, item 11) expressly allows it for the newsletter, with permission and audit log. Tags still never lift
  an unsubscribe.
- **Never:** undeliverable („dauerhaft ausgeschlossen“) addresses; deleted ones are not in the list, assistant and
  administration do not find them. Whoever has not unsubscribed is skipped.
- **Decision:** the queue run for the newsletter no longer checks the status „abgemeldet“, but the
  open link (unsubscribing deletes it); otherwise the confirmation mail would never go out.
- **Known limit** (lifted on 22.12., see the next entry on „Wieder anmelden“): only worked with one
  newsletter per customer.

## 2026-12-22 – Sentence about the images in the convert dialog (card C67540B4)

Decision: the dialog distinguishes: images from „Medien“ become „Bild“ blocks, other images stay in the
HTML piece.
Reason: the earlier sentence („Bilder … bleiben als HTML-Stück“) contradicted the line „Erkannt: … Bild“ below it.
Found in the process: the context for converting loaded no images, so in the running app a „Bild“ block was never
recognised. Now it loads the images from „Medien“ whose key is in the HTML.

## 2026-12-22 – Roles and access per newsletter, conversion of the permission groups (card D3818C8E)

Implementation of `docs/konzept/newsletter-list.md`, sections „Rechte“ and „Umstellung des Bestands“.

- **Roles are global**, an access is person + role + one newsletter or one newsletter group
  (`access_grants`). A role may only be changed by someone who has its permissions everywhere it is granted
  (superadmin always), otherwise a change on one newsletter would grant permissions on someone else's.
- Only a role that nobody has can be deleted.
- **The selection of individual lists per permission group is dropped**: there is only one list per newsletter. A group
  that did not cover the list only loses the permissions on the list in the conversion.
- **Whoever had no permission at all no longer sees the newsletter** (concept: invisible without permission).
- The conversion is purely additive. The old tables stay for the way back; after a rollback and a renewed update there
  is no second conversion, so changes from the old version are left out.
- **Later migrations that distribute a new permission write to `role_rights`**, not to `user_group_rights`.
- The application reports ready only once the conversion has run, not already with the tables.
- **Roles for a newsletter group are only granted by whoever manages all newsletters** (only this person maintains
  groups anyway; otherwise the limits across all newsletters of the group, including future ones, would have to be
  checked). No notification mail goes out for this, unlike when adding to a single newsletter.
- `deploy/compose/update.sh` calls `newsletter migrate` while the old app is still running. This way the installation
  stays on the old state if the pre-check fails (Swarm already does this with the migration job).

## 22.12.2026 – Editor: rework after the acceptance (card 8F14B715, f-14abd82c)

- **Decision:** if creating or saving fails in full screen (mandatory field, conflict, connection), full screen ends and
  the bar names the reason; this applies to new drafts, paused sends and „Mails an Leser“.
- **Decision:** the comparison reads HTML mails like the recipient (words of the HTML, text version only if it says
  something of its own). If the words are the same and only the HTML differs, it says so.
- **Decision:** „Speichern“ (button, Ctrl/Cmd+S) always keeps the state before it as a version (`pressed`); only the
  automatic saving stays at most one version per two minutes. Versions are numbered.
- **Decision:** „Frühere Fassungen“ and „Vollbild“ always carry text. For that, the sentence „Zuletzt gespeichert …“ is
  only there for screen readers below 1536 px (button shows Speichern/Gespeichert); problems stay visible.
- **Decision:** on the phone and in small windows the toolbar sticks below the header bar (60 px), on the laptop to its
  own column. **Open for Lino:** should the preview in full screen be beside the HTML (field narrower there)?

## 2026-12-22 – Inserted mails on the phone (card C67540B4)

Decision: on narrow screens the editor starts in „Handy“ width. In „Text ändern“ a mail that is still wider even then
(fixed columns) is scaled down as a whole, as in the comparison of converting.
Reason: it was cut off on the right; scaling down works for every mail and changes nothing in its HTML.

## 22.12.2026 – Editor: second rework after the acceptance (card 8F14B715, f-14abd82c)

- **Decision:** „Speichern“ (button, Ctrl/Cmd+S) always keeps the saved state as a version, even if the draft had saved
  itself before. For that the button stays operable („Gespeichert“, styled quietly). The state before it still follows
  the two-minute rule. **Reason:** after self-saving (1 s) the button was locked, intermediate states got lost.
- **Decision:** the comparison names link targets and image addresses; the text version appears if not both HTML states
  already say it. The list of versions shows the words of the HTML instead of the text version for HTML mails.

## 2026-12-22 – System mails and pages to readers redesigned (card 055890AC)

- **Decision:** contact data (six optional fields) and logo belong to the newsletter (`mandanten`), not to the
  individual template: administration „Einstellungen“ and assistant `newsletter_settings_save`. Empty fields do not
  appear.
- **Decision:** one common frame for the four system mails (logo, blocks, footer) instead of logo and footer in every
  template. The four pages show the same details.
- **Dimensions:** logo fitted into at most 180×72 pixels, never enlarged; flush at the top in the bleed, distance on the
  left half the logo width; no line below it. As fixed pixel values, because mail programs do not calculate.
- **Decision:** if the sender is only called „Newsletter“ or is empty, the contact name takes its place
  (otherwise „Newsletter von Newsletter“).
- **Decision:** the default templates are built from blocks (heading, sentence, button, note); the text version
  follows them. Own versions already applied stay unchanged; own HTML only gets the footer.
- **After the acceptance:** the footer below own HTML brings its own background (light: white, dark: dark), because the
  surface beneath is unknown. No rebuild of the own HTML itself (line and logo in it belong to the person).

## 2026-12-22 – Renaming also in the administration (card AB3A585F, finding B3)

- **Decision:** the page „Newsletter“ is also visible to people with `newsletter.bearbeiten`. They only see there
  the newsletters for which they have the permission, and only „Umbenennen“ (plus the address of the signup page; the
  button „Wechseln“ has been removed since 23.12., see below).
  Creating, groups, archiving and deleting stay with the superadmin.
- **Changes the decision of 21.12.** ("now renames only in the chat"). **Reason:** every feature exists for
  people and for agents (Lino's rule of 18.12., acceptance f-ded3cd50). The name is still maintained only in this one
  place, there is no second page.

## 2026-12-22 – After the way back „Text ändern“ opens

Decision: if the blocks are dropped and inserted HTML is there again, the editor switches from „Gestalten“
to „Text ändern“ (without editing of the texts: „HTML“), as an inserted mail otherwise also opens.
Reason: „Gestalten“ showed an empty mail there; that looked like data loss.

## 2026-12-22 – Second deletion path removed (card D5DC4DA1)

- **Decision:** a newsletter is deleted only by `customer_lifecycle::delete` via `removal::wipe_customer`.
  `removal::delete_customer`, `removal::delete_newsletter` and the test short forms `check_confirm_token` and
  `check_unsubscribe_token` are removed; tests check links via `bestaetigung` and `abmeldung` like the program.
- **Reason:** the functions had no caller in the program, the message and the check "mails in flight" existed twice.
  Whoever later wants to delete a single list within a newsletter builds that onto the living deletion path.

## 2026-12-22 – update.sh fetches itself, keeps the Git folder small and reconciles local changes (card C8FE5D64)

- **One source:** everything around Git is in `scripts/pull-deploy.sh`; `update.sh` of both ways calls it and restarts
  itself once if files changed (`NEWSLETTER_SKRIPTE_GEWECHSELT`). **Reason:** one way for both channels, and
  the script can be taken over unchanged into other projects.
- **Look first, then change:** the new state is fetched into a throwaway repo and compared; on a contradiction
  the folder including `.git` stays unchanged. **Reason:** "stop before every change" („vor jeder Änderung anhalten“).
- **Local changes** without contradiction stay (replaces "update.sh refuses on local changes"). They are
  named at every run; the way back to `main` via pull request remains. **Reason:** Lino's requirement of 21.12.
- **Never skip silently:** if Git cannot read the folder, `update.sh` aborts; `--dry-run` in the channel
  `stable` reads the latest release and compares its state. **Reason:** otherwise one believes it has been fetched
  (acceptance 22.12.).
- **`--rollback` and `--redeploy` fetch nothing; `--no-fetch` for emergencies.** **Reason:** the way back and new
  settings must not depend on GitHub.
- **`stable` with `--tag` does not switch the scripts** (as before). **Reason:** a targeted state is a single manual
  step; a script state from before this flow should not come back with it.
- **Only an operations checkout is shrunk:** branch `deploy` or state `deploy-*`, with `.env`, without
  source code files, without own commits, stash, worktree or further remote.

### Common template for the other server projects

For torwache, thermoctl-fleet, turaco, weather-backend, form-backend, lab-hub, timetrack-backend and todo:

- **Take over unchanged:** `scripts/pull-deploy.sh` (no project names in it; switches `--dry-run`, `--tag`,
  `--shrink-only`, `--report-change`, `--dir`). Prerequisite in the project: branch `deploy` with a fixed file list, per
  release a tag `deploy-<Version>`, `.env` in the project folder.
- **Per project:** the call at the start of `update.sh` including restart with loop protection (variable
  `<PROJEKT>_SKRIPTE_GEWECHSELT`), switch `--no-fetch`, the probes from `scripts/test-deploy-skripte.sh`
  (section „update.sh: fetches the operating files itself“).
- **Open (decision needed):** in parallel PR #248 proposes `deploy/common/` as a common source (not yet
  merged, used by no script). Before the takeover into other projects one of the two sources has to give way.
- **Open:** the deviation check (comparison of the copy with this source in the CI of the other projects) comes
  with the takeover there.

## 2026-12-22 – Pre-checks of a version run in the update script (card C8FE5D64)

- **Decision:** `update.sh` (Compose and Swarm, also `--dry-run`) runs the check itself with the new image,
  before confirmation, backup and switching over. On an error nothing changes. **Reason:** Lino 22.12. 09:18: "The
  update script should do that" („Das soll das Update Skript machen“).
- **Whether an image has something to check** the script reads from the program (as with the customer separation).
  **Reason:** this also applies to the already published 0.23.0; older images would start the server on an unknown
  command.
- **No check** on first installation, on the same state and when stepping back to the remembered predecessor.
  **Reason:** a state that has already run here has passed it; 0.23.0 also checks already converted data.
- **`access preflight` reports „nichts zu klären“ after the conversion.** **Reason:** „Nur vorgemerkt“ is normal
  afterwards and would have blocked every later update.
- **Dry run:** loads the new image and starts a short-lived check container or service, otherwise it changes nothing.

## 2026-12-22 – Status line of the security check as a setting (card 4E74AE45, invisible part)

- **Decision:** one value visible/hidden per newsletter (default hidden) and per integration an own choice
  (signup page, each form) or „wie beim Newsletter“. Stored in `signup_guard_settings` and `optin_ways`
  (migration 0072, only additional columns). **Reason:** Lino 22.12. 10:44 item 3; "global" here means per newsletter,
  like all switches of the sign-up protection. There is no installation-wide level.
- **Decision:** the delivered script `/protection/api.js` (addition `src/status_line.js`) asks for the value per form
  at `/protection/v1/status-line`; it is not in the embed code. **Reason:** takes effect without new code and without
  writing the forms of all newsletters into a common script. Without an answer the line stays hidden.
- **Decision:** visible means: the sentence is in the reserved message line below the button (embed code and
  signup page), not above the button. **Reason:** one element, same form height (762A1AFE). Only code from before 0.22
  shows the check's line in its old place.
- **Decision:** the embed code no longer sets `data-status` (changes 762A1AFE); a website's own `data-status`
  takes precedence. **Consequence:** code copied with 0.22.0 to 0.24.0 carries `data-status="screen-reader"` and stays
  hidden until it is inserted again.
- **Open:** the switch in the administration (card 93BCF6BA) follows after Lino's yes to the bundled concept
  (`brain/nl-visible-bundle-concept`); the route for it stands. The standalone Torwache gets the same value later.

## 22.12.2026 – „Wieder anmelden“ without customer level (card 3E487ABA, Lino: "There are no customers any more", „Kunden gibt es nicht mehr“)

- **Decision:** the assignment runs via the newsletter of the address: it is signed up to the one from which it
  unsubscribed (with several, the most recently left one that the person at the button may change). The message „geht
  noch nicht“ is dropped, in the administration and in the assistant (`contact_resubscribe` knows `newsletter`).
- **Reason:** the function still assumed "one newsletter per customer". The customer level (`mandanten`, `mandant_id`)
  is still in the code and is not rebuilt here.
- **Consequence:** the confirmation sending finds the newsletter via the open link (`abos.confirm_token`). The audit
  log names the newsletter's name instead of „Newsletter“.

## 2026-12-22 – Paths in English, old addresses stay valid (card E6D09A52)

- **Decision:** all paths are English (`/admin/…`, `/subscribe`, `/confirm`, `/unsubscribe`, `/preregistration/…`,
  `/c/<kennung>/…`, `/photos/…`, `/theme.css`, `/api/…` including the administration API; `mandanten` is called
  `customers`, `versaende` in the API `campaigns`). The earlier names are now only in `src/legacy_paths.rs`.
  `/mcp`, `/.well-known/…`, OAuth, `/health`, `/healthz`, `/ready` are unchanged. Query parameters, JSON fields,
  tool and command names follow with card 94EAB215.
- **Old addresses:** page requests are redirected with 307 including the token; POSTs and files (photos, colours, icon)
  are served directly. `/verwaltung/` itself is served instead of redirected, because an installed iPhone app cannot
  leave its scope; in the browser the address changes to `/admin/`. A live session moves to the cookie path `/admin`
  on the first request.
  Because the browser does not send the old cookie along to `/admin`, the page without a sign-in asks
  `/verwaltung/move-session` once and thus gets the session also when `/admin` or `/` is opened directly.
- **Reason:** Lino's requirement (code and addresses English, visible things German). Links in sent mails and older
  PHP copies must never break.
- **Replaces:** the statement that the API paths (`/verwaltung/api/versaende`) stay unchanged.

## 2026-12-22 – Abolished `.env` names are notes (card EA751D25)

- **Decision:** the abolished names are a fixed list in `deploy/swarm/lib.sh` (`RETIRED_TO_ADMIN`,
  `RETIRED_FIXED`). `settings.sh` reports them as a note, including passwords contained in them, and offers „Alte Zeilen
  aufräumen“ (`--cleanup`): comment out with a backup, delete passwords and keys as with `--unset`.
  `update.sh` (Swarm and Compose) offers this once after the run; on No a comment remains in the `.env`.
  Without a terminal or with `--yes` it changes nothing and only names the menu item.
- **Reason:** the check called them typos and thereby blocked every change (HITL 22.12., v0.24.0), although the
  CHANGELOG 0.17.0 says they did no harm. Whoever abolishes a variable enters it into the list.

## 2026-12-21 – AI help in the mail editor (card C9C4F5F2)
- **Proposals only:** the AI help (rewrite mail, rephrase/shorten/improve text, repair HTML) never saves
  anything. The answer comes with before/after, only „Übernehmen“ changes the mail (one „Rückgängig“ step). Test mail
  and approval stay as usual. Reason: Lino's requirement; a mail to many must never come from an AI unchecked.
- **One function, two accesses:** `ai_assist::suggest` is the only place that asks Claude. The interface (dialog
  „KI-Hilfe“, `POST /admin/api/ai-assist`) and the MCP tool `ai_assist` call it; both need „Versand
  bearbeiten“. The key is not set via the assistant (a secret does not belong in a chat), only in the
  interface under „Server“.
- **Key, model, limit are settings of the installation** (page „Server“, operator only, passkey confirmation as with
  the other server settings): key encrypted in `einstellungen` (AES-256-GCM like the mail server
  credentials), never shown, never in the audit log (only „Claude-Schlüssel geändert“), never in the repo. Model to
  choose: `claude-sonnet-5-5` (default) or `claude-opus-5-5`. Without a key the button is visibly locked with the note
  „In den Einstellungen einrichten“ (a click explains it and points the operator to „Server“).
- **Limit per person and day** (default 30, at most 1000), day by Berlin time, table `ai_usage` (counters only,
  no content). A failed or unusable call does not count (it is given back).
- **No recipient data to Claude:** the request knows only description, selection and draft content; there is no field
  for recipients, draft number or customers. A test checks the text sent.
- **Proposals have to be usable:** blocks are checked as on saving (without image blocks, https only);
  HTML with scripts, forms, `javascript:` or event attributes is rejected (422), not sanitised. Error,
  timeout, refusal and limit say in simple words what is going on; no text of the API reaches the person.
- **Raw HTTP instead of SDK:** the official Rust SDK `anthropic` is a beta with its own HTTP/TLS stack; the program
  already has `reqwest` (rustls), and the multi-arch images are only built by the CI. One request `POST /v1/messages`
  (`anthropic-version: 2026-10-21`, `output_config.effort`, `fallbacks: "default"` with beta `server-side-fallback-2026-07-01`,
  without `temperature`/`budget_tokens`/prefill) is small enough. Answers are in `<result>…</result>`.
- **Test hooks:** `NEWSLETTER_CLAUDE_API_URL` and `NEWSLETTER_CLAUDE_TIMEOUT_MS` only apply in the E2E build; tests
  and CI talk to a fake, never to the real API.
- **Migration** 0075 (`ai_usage`); renumbered when merging on 22.12., because 0067 to 0074 are taken.
- **Assistant access (OAuth):** `ai_assist` needs the scope „Im Chat arbeiten“ (`assistent.versenden`), not just
  „ansehen“: it calls a paid foreign API and uses up the daily limit, and a proposal is only useful for saving.
  Reason: a token that may only read should consume nothing.
- **Page „Server“ stays one screen:** two columns, chat and AI on the left (assistant, photos from the chat, AI help),
  the network on the right (mail servers in the own network, proxies) and below it „Speichern“. The AI help is a small
  card (state, model, limit) with „Einrichten …“/„Ändern …“; key, model, limit and removing are in the dialog with its
  own „Speichern“. Reason: overview pages must not scroll at 1280×800 (layout test), not even with the
  wider font of the CI; „Speichern“ in the page head wrapped there into a line of its own.

## 2026-12-21 – Senders and domains beside the mail servers (card CE415332)

- **Sender is an object of its own** (table `senders`): name, address, reply-to, mail server, DKIM way.
  Newsletters choose a sender instead of a mail server; the mail server is now only the access (host, port,
  sign-in, limits). Reason: Lino (HITL 12:47, 14:25); a domain with its DNS records belongs to the sender,
  not to the outgoing mail server.
- **Migration without duplicate fields:** per mail server one sender from its previous sender columns; the
  previous default becomes the default sender, the assignment per newsletter becomes the choice of its sender. The old
  columns stay for the way back (expand only), only `senders` is still read. The view
  `customer_mailservers` delivers the sender fields from `senders`; the send path thereby stays unchanged.
  Duplicate servers from migration 0057 stay, cleaning up is Lino's business.
- **Creating a mail server with sender fields** (setup scripts, MCP `mail_server_save`, seeds) creates its first
  sender along with it. The interface no longer asks for these fields; they are under „Absender“.
- **DKIM, two ways (decided):** „Newslettersystem signiert selbst“: RSA 2048 per sender, private key
  stored encrypted, selector `nl<id>`, signs relaxed/relaxed over From, To, Subject, Date, Message-ID,
  Reply-To, List-Unsubscribe, List-Unsubscribe-Post. „Schlüssel vom Mail-Anbieter“: check only, optionally with a
  selector. Switching own → provider deletes the key, back generates a new one. Signing uses an own
  signer on `ring` (RFC 6376), not `lettre`'s DKIM: its dependencies (`rsa` 0.9,
  `curve25519-dalek` 4) have open security advisories; keys are generated by `rsa` 0.10. A unit test checks the
  signature independently with the published key.
- **DNS check moves from the mail server to the sender** (replaces the DNS part of 535C313E): „Verbindung testen“ now
  checks only the connection. SPF proposal: known provider via `include:`, a server entered as an IP
  address via `ip4:`/`ip6:` (`a:<IP>` would be invalid), otherwise `a:<host>`; an existing
  record is extended, never duplicated. Without operator permission no value from the host (credentials). DMARC proposal
  `p=none` with `rua` to „Antworten an“, otherwise the address. The state per sender (set up, still missing, not
  checked) is stored, so that lists work without a DNS query. A record in the state „offen“ (present,
  but not confirmable from here) does not count as „fehlt“ but as „nicht bestätigt“; box and warning
  add „kann trotzdem stimmen“ like the line itself.
- **Send report names the mail server, not the sender (decided after acceptance f-5d82ede1):** the report
  records which way a send went out; the sender address is in every sent mail and in the
  draft. Also storing the sender in the report would mean fixing it at send time, so that a later
  changed sender does not falsify the old report. That is a small card of its own, if Lino wants it.
- **Warning on sending:** test mail and approval (interface and MCP) name what is missing for the domain; sending
  still works. Reason: Lino sets the DNS records, and a missing record should not block a send.
- **MCP:** `mail_server_assign` and `mail_server_default` are dropped; new are `senders`, `sender_dns`, `sender_assign`
  (permission „Mailserver einrichten“) as well as `sender_save`, `sender_default`, `sender_delete` (operator only).

## 2026-12-22 – Senders merged into `main` (card CE415332)

- **The migration is called `0073_senders.sql`** (previously 0067, briefly 0072). Reason: `main` occupies 0067 to 0072;
  the branch was never published, no installation has the old number.
- **Roles (0071) apply to senders as to mail servers:** reading, assigning and checking with `mailserver.verwalten`,
  creating, changing, deleting and default only for the administration of all newsletters. `mail_server_assign` and
  `mail_server_default` are dropped in favour of `sender_assign` and `sender_default`. Reason: every feature only once.

## 2026-12-22 – The image smoke is an update run from the previous release (card CE415332)

- **Decision:** `scripts/smoke.sh` sets up the installation with the published v0.24.0 image (mail server stored as
  its administration does it), then starts the built image on the same database and requires the default sender
  and the confirmation mail. Nothing is entered again after the update.
- **Why:** After the senders migration (0073) the old smoke inserted a mail server without a sender and failed. The
  program was right: every existing mail server becomes a sender. The smoke now proves exactly that, per architecture,
  instead of copying the new schema by hand.

## 2026-12-22 – Signup mails, remaining parts: stage F of the signup page (card DD603CB1)

- **No pre-registration mail:** of the three mails in the concept there are confirmation and welcome. Pre-registration
  („Vormerken“) is dropped (Lino 20.12., review 0FA3476B), tags trigger no confirmation of their own (card 2C527233).
  None is rebuilt.
- **Introduction:** up to 1,000 characters with line breaks (migration 0074, only wider columns). Heading and subject
  stay single-line up to 200 characters. **Reason:** accepted concept (review 6193FF62), stage F.
- **Sentence beside the checkbox:** under „Einstellungen“ and for the assistant read-only, with its state. The page
  itself writes it in `App.svelte`, the server builds it in `newsletter::consent_sentence`; the browser test compares
  both. **Reason:** the sentence is the proof of consent and stays part of the program.
- **Concept in the repo:** `docs/konzept/signup-mails.md` is now on `main` (the code already referred to it).

## 22.12.2026 – Comparison names image names, „Speichern“ answers (card 8F14B715, findings N5 and N6)

- **Decision:** the comparison names images with file name and description, never with a `cid:` or `/media/` address;
  „in die Mail eingebettet“ is stated with it, so that a change of only that stays visible too. **Changes** the decision
  of the second rework ("names image addresses"). Targets of foreign links still appear as addresses.
- **Decision:** after „Speichern“ or „Gespeichert“ the button shows „Fassung gesichert“ for four seconds (also visible
  on the phone, without a mouse pointer). The next change takes the answer back immediately.
- The sentence in the dialog „Empfänger abmelden?“ (card 3E487ABA) had already been corrected (e8d90998, PR #282).

## 2026-12-22 – System mails: margin like the pages, article with the sender name (card 8179E54A)

- **Margin:** text, button and footer of the four system mails are indented as on the reader pages (48 px, on the phone
  24 px); the logo stays at half the logo width, the pages stay unchanged. **Reason:** Lino 22.12.: "From picture 5 on,
  that looks more coherent with the left margin" („Ab Bild 5 sieht das mit dem rand links stimmiger aus“).
- **Article:** „von/bei <Absender>“ in mails and pages to readers gets the article from the first word of the name
  („…praxis“, „…klinik“ → „der“; „…verein“, „…zentrum“, „…institut“ → „vom/beim“). Only safe words are in the
  list, all other names stay without an article. **Reason:** no new field that someone has to fill in, and no
  customer data in the program. Also applies to „von {{customer}}“ in own texts.
- **Not changed:** the sentence beside the checkbox on the signup page (proof of consent).
- **Waiting page:** „Wer schon angemeldet ist, muss nichts weiter tun.“ Some forms send signed-up people a
  mail, so the page no longer promises anything about emails (and still does not reveal who is signed up).

## 2026-12-22 – HIG check of the administration: 44 px only on touch, editor and menu exempted (card FF25E07D)

- **Decision:** the minimum size 44 × 44 px applies via `@media (pointer: coarse)` to buttons, button links, fields and
  tabs in the content and in the header. Computers with a mouse stay unchanged. Editor (7A0B5C05, BDCDE5EA) and side
  menu (BB05585F) are rebuilt in cards of their own and only get findings (`docs/hig-pruefung.md`).
- **Reason:** Apple HIG hit target, without making the pages that fit on 1280 × 800 higher and without conflicts with
  the ongoing rebuilds.

## 22.12.2026 – Editor: finishing touches to the save button and the list of versions (card 7A0B5C05)

- **Comparison and confirmation** were already built by the rework for card 8F14B715 (PR #289) (image names instead of
  addresses, „Fassung gesichert“). It stays; no second solution (preview images rejected).
- **Button:** with a saved draft „Fassung festhalten“ instead of „Gespeichert“. **Reason:** the button says what it does.
- **List:** the topmost entry is called „Jetziger Stand“ if it is identical (no „Wiederherstellen“); otherwise „Danach
  geändert: …“. For this the dialog loads the versions (at most 30) one after another. **Reason:** N7; no data model.

## 2026-12-22 – Page transitions: only the new page is shown, wide pages are wide while loading (card 2B88EEE3)

Changes the decision of 2026-12-21 (card FCE7E435) "old page out in 120 ms".

- **Decision:** During a page change the old page is not drawn at all; only the new one fades in and slides 28 px in
  200 ms. Directions, reduced motion and browser support stay as they were (`verwaltung.css`, "Page transitions").
- **Decision:** A page that ends up wide carries the class `page-wide`, also on its loading placeholder (draft, mail to
  readers), so its width is set in the same moment as the page change and not again when the content arrives.
- **Reason:** Lino 22.12.: "It partly overlaps there" („Da überlagert sich das teils“), "And when the page then gets
  wider, that bugs around too" („Und wenn die Seite dann breiter wird buggt das auch rum“). The
  cross-fade showed both pages half transparent, the old picture was scaled to the new width, and "Mails an Leser"
  widened only after loading.
- **Checked, unchanged:** The loading placeholder appears 200 ms after the page change starts, so it fades in as the
  slide ends and lies over no other content (`Laden.svelte`). When the content arrives, the width stays; the inner
  arrangement still changes, because the placeholder of the draft and of "Mails an Leser" is a generic form.
- **Test limit:** Headless WebKit does not photograph the new page during a view transition (also not on a minimal
  page), so the mid-change pictures from WebKit only show that the old page is gone.

## 2026-12-22 – „Text ändern“ in mails made of blocks (card BDCDE5EA)

- **The same tab, no second way:** block mails get „Text ändern“ (the same interface as inserted
  HTML) instead of a second input way on the canvas of „Gestalten“. Replaces "Not for mails made of blocks" of
  21.12. for the administration; the assistant continues to change blocks with `entwurf_speichern` (`blocks`).
- **The change goes into the block, not into the HTML:** `campaigns/text-edit` takes `blocks`;
  `src/mail_blocks/places.rs` replaces only the typed place in the markup, HTML and text version are built by the block
  editor as before.
- **Formatting stays:** input that would change the markup (such as `**`), and emptying a place, are rejected with a
  note. Reason: bold, italic, link and list must not flip unnoticed while typing.
- **Where:** drafts and mails under „Mails an Leser“, not the reader pages (those are changed in their blocks; 106CCA0B
  for inserted HTML there stays open).
- **Rework after the acceptance:** the address field of a link lies below the link on the mail, messages are
  below it. **Reason:** nothing may shift the mail under the mouse (double click).
- **Rejected means not saved:** saving, test mail, approval and apply are locked; switching the kind
  and undo ask first. Taking over the other inputs individually would be an extension of its own and is not built.

## 2026-12-22 – Administration mails designed: draft first (card 4CCE1B92)

- **Decision:** one common layout (`src/admin_mail.rs`) on the frame of the system mails: accent line and
  sender name, heading, text, one button, validity, link to copy; nothing is loaded afterwards. For now only
  invitation and send report, the other mails follow after Lino has seen it.
  **Reason:** card: draft first; the frame is already built to work light, dark and in Outlook.
- **Decision:** the send report gets the button „Bericht ansehen“ (`/verwaltung/campaigns/<id>`), the link
  is also in the text version. **Reason:** the mail should have one clear button; text and HTML say the same.

## 2026-12-22 – Links from mails name the newsletter (card 4CCE1B92, acceptance)

- **Decision:** the report link is `/admin/campaigns/<id>?newsletter=<id>`. The interface remembers the
  newsletter for this tab and removes the addition from the address. **Reason:** a tab opened from the mail
  otherwise took the person's first newsletter and did not find the send.
- **Decision:** the note „Was tun?“ names „Empfänger hinzufügen“ (mail and assistant). **Reason:** it claimed that
  addresses could not be entered; the administration can do that.

## 2026-12-22 – Draft of the administration mails approved, merged (card 4CCE1B92, f-25cb9645)

- **Decision:** PR #275 goes to `main`. **Reason:** the draft is approved according to the order. The mails thereby take
  over the meanwhile indented frame of the system mails; the other administration mails follow separately.

## 2026-12-22 – Subpages stay in the loading state: cause and time limit (card 360BE715)

- **Cause (reproduced):** if the browser aborted a running request (reload, close tab, switch newsletter),
  the server dropped it in the middle of reading a database reply. The connection was then unusable, and
  its slot in the pool (10) did not come back. With every lost slot all pages wait longer; without a free slot
  nothing answers any more until the health check in the Swarm restarts the program. In a Swarm with a 1 ms path to the
  database, 75 aborted page requests were enough. Trace in the log: „error occurred while testing the connection
  on-release“ and „pool timed out while waiting for an open connection“.
- **Decision:** every request runs to the end on the server, even if nobody is waiting any more (`run_to_the_end` in
  `web.rs`, outermost layer); the check behind `/ready` likewise. **Reason:** fixes it for all paths in one place,
  and a change never stays half done.
- **Second cause (reproduced):** on a quick back and forth the older page change ran after the newer one and
  permanently showed the wrong page. A page change now reads the address only when it really runs
  (`showAddress` in `api.svelte.ts`).
- **Ruled out:** idling. In the local Swarm (nginx with HTTP/2, routing mesh) all pages loaded in about 0.2 s after a
  17-minute pause; the program queries the database every 5 seconds, so the connections never rest for long.
- **Time limit:** reading requests 10 s, then exactly one silent retry, after that a message with „Erneut versuchen“.
  A retry only happens if no usable answer came (time, connection, cut off, no JSON); an error that
  the server itself names the page shows immediately. **Changes** "No automatic retrying" of 16.12.
  (card 6665C074), as requested on the card.
- **Writing requests** are never retried and have no time limit (an import takes minutes). If their
  answer is unreadable, the page asks to reload and look, instead of claiming „gespeichert“. Previews
  (POST, change nothing) have 20 s, without retry.
- **„Zuletzt benutzt“ of a session** is saved at most once a minute, previously on every request. **Reason:**
  all requests of one person waited for the same row; measured up to 6 s under load. The sign-out after 8 hours of
  idling thereby comes at most one minute earlier.
- **Left page:** its read requests are aborted, so that a slow one does not hold up the next page.

## 2026-12-22 – One function for German time (card 299AC13E)

- **Decision:** `german_time` in `src/german_time.rs` is the only conversion from UTC to German time
  (plus `midnight_utc` for the opposite direction "start of day"). All displays and calendar days go through it.
  **Reason:** the conversion stood separately in seven places, two had forgotten it.
- **Administration:** always shows times in German time, even if the computer is set to another zone.
  **Reason:** administration and assistant name the same time of day for the same event.
- **Replies to the assistant:** all time fields of the data carry German time with the offset to UTC
  (`…+01:00`), switched in one place (`german_stamps` in `src/mcp.rs`). **Reason:** the assistant often reads the
  data instead of the text. Notation in the text as in the administration: „16.01.2026, 00:30 Uhr“.
- **Individual sends** in the overview are under the German day; only the sums per day stay UTC.
- **Stays UTC:** CSV exports (columns say „(UTC)“ or are data exchange) and the days of the overview charts.
- Entries „abgemeldet seit …“ already logged are not changed afterwards.

## 2026-12-23 – Laborglas look: all other pages (card 5FD682EB)

- **Drafts and sends as envelopes** (template): the subject in the window as the title of the entry, below it state, date
  and numbers. On the phone the state therefore sits below the envelope instead of beside the subject. Multiple selection
  sits as a tick in the corner of the envelope. **Reason:** template; nothing twice (subject only once).
- **Sign-in and setup pages of the administration** without the accent colour of the settings (orange as the main button).
  This replaces the “for now” from part 1. **Reason:** they belong to the administration; the readers' pages and mails
  keep their colour.
- **Built on** `brain/laborglas-pages-5fd682eb` with part 1 in it; so all pages are converted, and the condition from
  part 1 no longer stands in the way of merging into `main`.

## 2026-12-23 – Laborglas look, part 1: basic framework and overview (card E8A95BD2)

- **Decision (Lino 23.12., on the third version of the draft: „Ja bitte bauen“):** replaces the calm dark blue version
  (`brain/calm-design`), whose frame is taken over. It is built on the collecting branch
  `brain/laborglas-ui-e8a95bd2`; into `main` only when all pages are converted. Reason: no mixed state in a release.
- **Colour rule:** orange only for the main button, the icon of the current area, charts and progress, the most important
  number per view. Petrol only for the second data series (unsubscribes). Red only for failures, a small yellow dot for
  unconfirmed, everything else grey. All colours are in `frontend/src/verwaltung/tokens.css`.
- **The accent colour from the settings no longer colours the administration,** only the signup page, reader pages and
  mails of the customer (unchanged) and for now the frame of the administrator sign-in. Reason: colour rule.
- **Font:** National Park for headings and numbers, self-hosted (`frontend/src/verwaltung/fonts/`, OFL, the licence is
  shipped with it and linked in the head of the page); text in the device's font. The CSP of the administration allows
  `font-src 'self'` for this.
- **Framework:** on the computer the sidebar floats, there is no top bar. Phone and tablet: bar with „Menü“, on the phone
  the four main areas at the bottom, on the tablet at the top. In the mail editor the bottom bar is dropped, the save
  button sits there. No airmail border and no coloured newsletter icon in the bar any more (not in the template); the
  icon stays in the browser tab, home screen and sign-in.
- **What the template lacks sits quietly:** switching newsletters in the head of the sidebar (the name is the selection),
  collapse and sign out as grey icons beside „Darstellung“ and one's own name.
- **Overview, changes “three charts” of 21.12.:** two charts as in the template; the large view of the sends opens via
  „Versände vergleichen“ in the card „Letzter Versand“. Unsubscribes are below the zero line (same scale) instead of
  hatched on top of the signups, so they stay distinguishable even without colour vision. The sentence „Die Achse beginnt
  nicht bei 0“ is in the large view. „Noch offen“ takes the place of the line „Keine Hinweise“.
- **„Neuer Entwurf“** is at the top of the overview (template) and replaces „Ersten Entwurf schreiben“. If the mail server
  is missing, it is grey, because then „Mailserver einrichten“ is the main button.
- **At 1280 × 800** charts and menu rows are a little lower than in the template, so that everything fits without
  scrolling (the decision of 21.12. still applies).

## 2026-12-23 – Add recipients and change address in the assistant (card C3108FCC)

- **Decision:** two tools `contact_add` and `contact_change_address` with the chat permission and the same permission as
  in the administration (`kontakte.anlegen` or `kontakte.aendern`). The steps behind „Empfänger hinzufügen“ are in
  `abos.rs` (`plan_add_recipient`, `add_recipient`) and are used by both; „Adresse ändern“ uses
  `adresse_aendern` as before. **Reason:** card; no second version of the rules.
- **Decision:** always with confirmation mail, without a prompt code; "only on express request" is in the
  instructions and the tool descriptions. **Reason:** like `contact_resubscribe`; before the click nobody is signed up.
- **Decision:** blocked (deleted) addresses only with `unblock` and the permission to delete. **Reason:** same
  rule as in the administration.
- **Open:** „Adresse ändern“ has neither in the administration nor here a limit per recipient (adding: 15 minutes,
  5 in 24 hours); every call sends a mail.

## 2026-12-23 – Number of backups not in `.env.example` (card CEA6587A)

- **Decision:** `NEWSLETTER_BACKUP_KEEP` is not in the template. Default 14 in `scripts/backup-db.sh`,
  change with `settings.sh --set`, existing `.env` entries are still read.
- **Reason:** Lino: in `.env` only what has to be fixed before the start.

## 2026-12-22 – AI help: models 5.6 and Haiku (cards 7A49BD4F, B839C706)

- **Decision:** the choice is `claude-sonnet-5-6` (default), `claude-opus-5-6` and `claude-haiku-5-5`; this replaces
  the 5.5 selection of 21.12. **Reason:** Lino (22.12. 22:23); there is no Haiku 5.6.
- **Stored 5.5 values** are mapped to the successor when read, without migration. **Reason:** on rolling back
  to the previous image the value stays valid there.
- **Haiku 5.5 without `fallbacks`** and without the beta header for it; a refusal is reported as usual. **Reason:** for
  Haiku there is no server-side fallback (skill claude-api). `effort` (`low`/`medium`) applies to all three,
  `thinking` and sampling parameters are sent for none.

## 2026-12-22 – A foreign verifier checks DKIM signatures in the tests (card 5F2552BF)

- **Decision:** `mail-auth` (test dependency only) checks the signature, also after the SMTP path against Mailpit
  (`tests/gemeinsam/dkim_check.rs`).
- **Reason:** the own reimplementation in the test had the same error as the signature (spaces at the start of lines
  removed, RFC 6376 §3.4.4 requires one) and was therefore green.

## 2026-12-22 – `git pull` in the release state fetches its own tag (card CA9FF6D9)

- **Decision:** if the folder is on `deploy-<Version>`, `remote.origin.fetch` points to exactly this tag, otherwise to
  the branch `deploy` (`scripts/pull-deploy.sh`). `git pull` reports „Already up to date“ there.
- **Reason:** the release commit is beside the branch. Taking it into the line of `deploy` does not help: the
  server clones are without history (`--depth 1`), Git does not know the ancestry there (reproduced in the test).
- **Limit:** a server that is still on a release with the scripts up to 0.26.0 keeps reporting it until the next
  `update.sh`; no new release changes that afterwards.

## 2026-12-23 – v0.26.1 builds on v0.26.0, not on main (card 5F2552BF)

- **Decision:** the patch release is created on the branch `release/0.26.1` from `v0.26.0` and contains only the
  DKIM fix and the `git pull` fix. **Reason:** since v0.26.0 `main` has the migration `0076` (PR #277); a patch against
  a fault should not convert the database.

## 2026-12-23 – Own key: never send without signature, selector via migration 0077 (card 5F2552BF)

- **Decision:** in the way „eigener Schlüssel“ the selector is always `nl<id>` and stays with every change. If
  selector or key are missing, the mail waits with a message instead of going out unsigned. The migration `0077`
  repairs existing senders.
- **Reason:** changing a sender emptied the selector, the mails went out without a signature.
- **On v0.26.1:** it thus contains exactly one migration (`0077`, changes only data, no schema). The number leaves
  `0076` of `main` free; the later update to `main` applies `0076` afterwards.

## 2026-12-22 – Test runs clean up after themselves (card D8A5B081)

- **Decision:** every test run (test process) names its databases `t_<Lauf>_<Zufall>` and holds, as long as it
  lives, the database lock `newsletter_testrun_<Lauf>`. At the end it deletes its databases; the next run deletes
  only those whose lock is free. **Reason:** about 2,200 databases left lying around (12 GB). The server releases a
  lock even after `kill -9`, age or process numbers would have to be guessed.
- **Decision:** databases of old test runs (`t_<16 Zeichen>`, without a lock) are only deleted once all their
  tables are older than 6 hours and nobody is connected; empty ones stay. **Reason:** a run with an old state
  can be running at the same time.
- **Decision:** tests and scripts name their process number to the program (`NEWSLETTER_EXIT_WITH_PARENT`); if the
  process is gone, the program ends. Only in the E2E build. **Reason:** after `kill -9` no cleanup runs in the caller
  any more, servers kept running for days.

## 2026-12-23 – Probe of the own DKIM signature under „Absender“ (card F3B00450)

- **Decision:** the page of a sender with an own key sends a test mail to the signed-in person
  and checks the returned original mail (file or pasted) against the key published for the domain.
  Nothing is stored. **Reason:** Lino 22.12.: "Implement now" („Jetzt umsetzen“). The program does not yet read a
  mailbox; the accepted check mail with fetching via IMAP (19.12., package C) presupposes the unbuilt fetching. Once it
  is built, it replaces the handing back in the same place, a second check way does not arise.
- **Decision:** checking is done with `mail-auth` (now a runtime dependency, backend `rust-crypto`), not with the
  own signer. **Reason:** a reimplementation would have the same error as the signature (see 5F2552BF).
- The explanation „An einer echten Mail prüfen“ remains only for the mail provider's key.

## 2026-12-23 – Send report: the server decides on the link to the recipient (card 4A197F8C)

- **Decision:** the report delivers `recipient_id` for an undeliverable address only if the person
  may open this recipient (permission `kontakte.lesen`, the same condition as the recipient page). The interface
  then shows a link, otherwise text.
- **Reason:** only one place checks the permission; a recipient who now belongs to another newsletter
  thus gets no link to „Nicht gefunden“. The mail „Versand abgeschlossen“ and the assistant stay unchanged.

## 2026-12-23 – Tests start the program in only one place (card D8A5B081, acceptance)

- **Decision:** the E2E tests start the program exclusively via `program_command()`; a test checks this.
  Whoever aborts a test run themselves cleans up immediately afterwards (`testdb::sweep_dead_runs`). **Reason:** a
  second start way without a parent process left a server behind after `kill -9`, and the abort test itself a remnant.

## 2026-12-22 – Address of the signup page changeable, earlier ones remain valid (card 088F4FEA)

- **Accepted:** `docs/konzept/address-and-paths.md` (branch `brain/address-concept-088f4fea`), according to the order
  accepted by Lino on 20.12., built according to the recommendations: first newsletter without an addition, earlier
  addresses forever, one window „Bearbeiten“ (variant A). Replaces "waiting for Lino" (19.12.) and "The path is fixed"
  (21.12., card AB3A585F). The own domain per newsletter (9BE7E000) was already built and stays as it is.
- **Decision:** only people who manage all newsletters may change it (as in the concept); whoever only has
  `newsletter.bearbeiten` still only renames. **Reason:** the address is unique across all newsletters.
- **Decision:** the assistant tool is called `newsletter_address_set` (concept: `customer_slug_set`). **Reason:**
  "There are no customers any more" („Kunden gibt es nicht mehr“, 22.12.).
- **Decision:** the table `former_customer_slugs` contains only former short names; the valid one is still on the
  newsletter. On deletion they move to `deleted_customers` and stay blocked.
- **Decision:** one update instead of two. **Reason:** the English paths (E6D09A52) are already in main; after a
  rollback only links with a meanwhile changed short name are missing (stated in the CHANGELOG).
- **Open (23.12., acceptance B2):** the concept provided for two updates (question 5). Whether one is enough has been
  reported as a follow-up question; until the answer, one update applies. **Reason:** with two, a release without the
  change function would have to precede.

## 2026-12-23 – Draft: the spam estimate is at the top of „Versand“ (card 6EB41730)

- **Decision:** in the column „Versand“ the spam estimate comes first, below it recipients, sender and
  text version. Test mail, code and approval stay fixed at the bottom. If the column continues below its edge, a line
  of its own below it says „Mehr darunter“ (covers nothing, a click scrolls on).
- **Reason:** at 1280×800 about 300 px remain above the approval block. Below recipients and sender the
  estimate was cut off mid-sentence. The number of recipients is additionally in the approval button, so it does not
  go out of view with the rearrangement. Replaces the order from the entry on the draft view (card 75584588).
- **Width:** the column is 19 rem wide (previously 17), the explanatory text of the warnings small (`text-xs`), so that
  two warnings fit completely at 1280×800. At 19 rem the editor loses 32 px.

## 2026-12-23 – v0.26.3: the serious findings from the bug hunt (card 37740B08)

- **Decision:** v0.26.3 is created like v0.26.1 on `release/0.26.3` from `v0.26.2` and contains only these eight
  fixes, without migration. **Reason:** the order; `main` has new things including migrations.
- **Decision:** approval freezes the signature besides the sender (`approved_config.signature`, the
  key encrypted as in `senders`; the key rotation covers it). Previously approved sends look it up
  via the sender address. **Reason:** "approved sends keep sender and server"; later changes to the
  sender must neither sign as someone else nor not at all. No migration, an older version ignores the field.
- **Decision:** a mail may take 120 s. If the mail server does not answer, the delivery is „unklar“ (do not
  retry), everything else via this server rests for 15 minutes. **Reason:** every new attempt costs a recipient
  and holds up the send loop for the whole time limit.
- **Decision:** a rejected sign-in (530, 534, 535, 538) is „wartet“, like a missing password.
- **Open:** a sender moved to another server while paused: „Fortsetzen“ still freezes the first
  sender of the old server (the sender address can change, the signature matches it). Not part of the eight findings.

## 2026-12-23 – Scheduled send (card 5DF8E4E1)

- **Accepted:** concept `docs/konzept/scheduled-send.md` (branch `brain/5df8e4e1-scheduled-send-concept`, `26fa08c8`),
  accepted by Lino on 22.12. in review 095D0F00; built according to its recommendations: recipients are those at
  approval (not later sign-ups); if the server was off at the desired time, it is sent as soon as it runs again.
- **Decision:** no new state: `approved` with `campaigns.scheduled_at` (migration `0079`), the deliveries
  carry the time as `next_attempt_at`. **Reason:** the send loop stays as it is, and a rollback to the
  previous image still sends at the right time.
- **Decision:** a time without offset is German time, in interface and assistant. The interface does not convert
  by itself. **Reason:** as everywhere in the administration (card 299AC13E).
- **Decision:** changing and cancelling only before the desired time; after that there is „Anhalten“ as before. Changing
  text or recipients only works via cancelling. **Reason:** an unchecked state never goes out.
- **Decision:** the question „Wann versenden?“ (as in the accepted design, a block of its own below the code)
  appears only once the test mail has been sent. **Reason:** nothing can be approved before that, and at 1280×800
  the notes of the spam estimate above it would otherwise not stay readable.

## 2026-12-23 – Draft: note on the spam estimate further up (card 6EB41730, acceptance)

- **Decision:** if the estimate in „Versand“ is pushed out at the top (after writing the text version),
  a line of its own above the column says „Spam-Einschätzung oben: <Ergebnis>“; a click scrolls there. The column
  does not jump by itself, because that would push the text field away while typing.
- **Reason:** otherwise one could approve without having had the estimate for the new version in view.

## 2026-12-23 – CI shorter: parts side by side, caches only from main (card BD6852E8)

- **Decision:** E2E runs in four jobs (`E2E_PART` in `scripts/e2e.sh`), the operating scripts in a job of their own
  `scripts`; `scripts/test-e2e-parts.sh` proves that the parts together give exactly the full run. **Reason:**
  the job `e2e` took 25 min in one go.
- **Decision:** the Swarm smoke runs per platform in two halves (`SMOKE_PART`) side by side on the same
  runner, not in separate jobs. **Reason:** this way build, smoke and push stay one job per platform; the checked image
  does not have to be handed over between jobs.
- **Decision:** only `main` saves Rust caches. **Reason:** 10.7 GB used with a 10 GB limit, every PR and
  probe branch created 400 to 800 MB and pushed out the caches of `main`.
- **State:** arm64 already ran natively (`ubuntu-24.04-arm`, without QEMU); there was nothing to shorten there.

## 2026-12-23 – Bounces: return address, fetching, display (card A4F0A6C5)

- **Decision:** the envelope sender only changes to the account of the mail server if the program signs
  itself, the account domain differs from the sender domain and the published DKIM record matches the key at send
  time (remembered for 5 minutes). **Reason:** otherwise DMARC fails (Lino 23.12., 12:10).
- **Decision:** account = user of the bounce mailbox, otherwise SMTP user, only if it is an address.
  **Reason:** sending services often have no address user; then everything stays as before.
- **Decision:** no new report: bounces are in „Nicht zustellbar“ of the send, with the existing
  plain-text reasons. „Nicht zustellbar“ means everywhere "rejected immediately or reported as a bounce".
  **Reason:** every feature only once; reasons only in one place (Lino 23.12., 12:14).
- **Decision:** the mailbox is set up only in the administration (password); `mail_servers` (assistant) shows
  the state. **Reason:** passwords are never entered via the assistant.
- **Open:** POP3 as fallback, the probe bounces and the number „nicht zuordenbar“ from `zustellung.md` are not
  built. In the way „Schlüssel vom Mail-Anbieter“ the return address stays the sender address.
- **Limit:** if the outgoing server rejects the account as envelope sender (such as a bounce mailbox that does not
  belong to the SMTP user), the test mail shows it; then enter the mailbox of the SMTP user.

## 2026-12-22 – Pictures of the settings show the place meant (card 055890AC, f-9a985d4f)

- **Decision:** state pictures of the settings are cropped to the window around the place meant, and it is outlined in
  pink; "filled in" is captured before the error cases. **Reason:** acceptance f-1596aec6 (N1, N3): whole pages without
  a marking, and an old error message below a correct address.

## 2026-12-23 – Form code: privacy link and one error message (card 83A29B69)

- **Decision:** the privacy address per form is optional; empty means the newsletter's applies. Allowed are
  `https://…` and an anchor `#name`; an anchor opens in the same tab, a full address in a new one. **Reason:**
  Lino 23.12.; pages with a collapsed privacy text expand it on a click on exactly `href="#name"`.
- **Decision:** an entered address stays with the form, even if it moves to another newsletter.
  **Reason:** it belongs to the website on which the form is embedded.
- **Decision:** the sent `consent_text` stays unchanged, the link is in a line of its own below it.
  **Reason:** the consent proof compares the text.
- **Decision:** the code and the own signup and unsubscribe page check the fields themselves (`noValidate`);
  `required` stays in the HTML. **Reason:** one message in one place instead of speech bubble plus message; without
  script the browser still checks.

## 2026-12-23 – Protection against bots: concept-independent parts (card 93BCF6BA)

- **Decision:** the field `turnstile` is still accepted in the administration API and MCP, the old column runs along.
  **Reason:** existing calls and going back to the old version work.
- **Decision:** the main switch is dropped only in the interface; `enabled` is on as soon as one entry is protected.
  **Reason:** one choice per entry is enough.
- **Decision:** the PHP library without a form keeps the switch for website forms. A new form
  gets the Torwache if this is on. **Reason:** previous behaviour remains.
- **Decision:** only an expressly chosen, impossible combination without confirmation mail is rejected.
  **Reason:** existing forms stay savable.
- **Not built (open until the concept):** own IP block list, public lists, history per entry (only
  daily numbers). The choice per form is for now in the form dialog.

## 2026-12-23 – Release only visible once the image is there (card 14B52CFB)

- **Decision:** a release is created as a draft. `image.yml` creates the tag `deploy-<Version>` after the multi-arch
  manifest (calls `deploy-branch.yml`, which no longer starts itself on release tags) and
  only then publishes the draft. Flow: `docs/ci.md`, „Release“.
- **Decision:** in the channel `stable`, `update.sh` asks the registry before every change (`docker manifest inspect`).
  Only „manifest unknown“ or „no such manifest“ means „wird noch gebaut“; other errors are reported by the pull as
  before. With `--tag` the previous message stays, because a mistyped tag is never built.
- **Addendum 2026-12-24:** on first installation `setup.sh` asks in the read-only pre-checks, before `swarm init`,
  database, secrets and `.env`. Only `update.sh` would have noticed it too late: „nichts geändert“ would have been
  wrong, and the same `setup.sh` command would have failed on the already existing `.env`.
- **Reason:** on 23.12. the release 0.27.0 was public from 20:17, the image only from 20:45; the update aborted with
  „manifest unknown“ after the operating files had already been switched.

## 2026-12-24 – Protection against bots: block list and public lists (card 91DB21BA)

- **Decision:** the own block list is checked by the program itself on submitting, not by the Torwache core. **Reason:**
  the core deliberately knows no block list (KONZEPT torwache, item 9); this way it stays unchanged.
- **Decision:** public lists are used by the core (only `raise`), loaded only as long as a newsletter has
  switched them on, in memory. **Reason:** no outward fetches that nobody wanted; after a restart
  they are loaded anew.
- **Decision:** if the newsletter's old Turnstile key is stored, the choice „ohne Torwache“ for the
  PHP library without a form is called „Cloudflare Turnstile“. **Reason:** exactly that happens then; „kein Bot-Schutz“ would be wrong.
- **Open (not in the accepted concept):** debug output in the Torwache widget (`data-debug`, change to the core) and the
  number of harder challenges per entry (card comment 5444766D).

## 2026-12-23: Sign-up protection on the current Torwache core, seal still off (card 29214EA5)
Decision: `verification` is at torwache `1556194`. The rate per address now only makes it harder, it no longer
rejects; `Retry-After` on the widget routes is thereby dropped. The new seal in the submit button is switched off in
the newsletter (`seal: "off"` in the delivered script).
Reason: the pilot rejected heavily used addresses. The seal is visibly new and only comes after Lino's yes.

## 2026-12-24 – Protection against bots: „Deutlich schwerer ab“ instead of „Abweisen ab“ (card 91DB21BA)

Decision: the own values are called `raise_at` and `slow_at`; the levels now only speak of harder challenges.
Reason: since card 29214EA5 the Torwache core no longer rejects anyone because of the volume; "reject" would be wrong.

## 2026-12-23 – Switch newsletters only in the sidebar (card 02CD2017)

- **Decision:** the button „Wechseln“ on the page „Newsletter“ is removed. Switching is only done via the selection
  in the sidebar; the page still shows „gerade gewählt“.
- **Reason:** every feature exactly once (Lino's rule of 18.12.).

## 2026-12-24 – Umlaut domain goes out in ASCII form, the input stays stored (card 0808F5D1)

- **Decision:** `From`, reply-to address, envelope and `d=` of the signature carry the domain as `xn--…`
  (`senders::ascii_domain`). In the database and on the pages the spelling with umlaut stays.
- **Reason:** with an umlaut `d=` was wrapped as `=?utf-8?b?…` and the signature was never verifiable; servers without
  SMTPUTF8 do not accept the address. The conversion at send time also works for already stored senders and
  sends, without migration.

## 2026-12-24 – History names a confirmation mail only once it is sent (card 56DAEE03)

- **State:** the card's case (already confirmed, cooling-off period) has been fixed since 21.12. by PR #219. Open was
  the case that the sending itself fails: the history still said „Bestätigungs-Mail verschickt“.
- **Decision:** „Empfänger hinzufügen“ and „Adresse ändern“ send the confirmation mail in the administration
  immediately (at most 30 seconds) instead of via the queue; the history entry is only created afterwards and names
  the result. The interface says so if the mail did not go out. The assistant (MCP) uses the same place
  (`web::MailRecord`).
- **Reason:** only this way is the result certain when the entry is written (as with the code for the address in
  emails). The public sign-up stays with the queue, otherwise the response time would reveal who is signed up.
- **Limit:** „verschickt“ means: accepted by the mail server. A later bounce mail does not change the entry.

## 2026-12-24 – Two shorter pages on the phone (card FF25E07D)

- **Decision:** below 640 px „Anderem Newsletter zuweisen“ for tags and forms is no longer in the row,
  but in „Bearbeiten“. Tablet and computer keep the button in the row; on every size there is exactly one way.
  **Reason:** review BFB660F1 (Lino 23.12.) concerned the long phone pages.
- **Decision:** the button is hidden via CSS, not removed. **Reason:** otherwise rotating the
  phone closes the open assign window.
- **Decision:** below 640 px the roles are collapsed and can be expanded individually; a newly created one is open,
  an unsaved selection is shown even when collapsed.

## 2026-12-24 – Scheduled send: the migration keeps the number 0079 (card 5DF8E4E1)

- **Decision:** `0079_scheduled_send.sql` is not renumbered, although 0.27.0 already ships `0080` and `0081`.
  **Reason:** on update `sqlx` applies every still missing migration, also one with a smaller number; the
  migration only adds a column of its own and depends on none of the later ones.

## 2026-12-24 – Prompt on every way out of unsaved input (card 3200D68D)

- **Decision:** besides menu, links and closing the tab, the browser's back/forward, „Abmelden“ and
  switching the newsletter also ask. All use `leave.ask`. If the person stays after "back", the page's address is put
  into the history anew (the forward entries are dropped).
- **Reason:** acceptance f-f2772987: via "back" and „Abmelden“ the text was lost without a question. When switching
  the newsletter the new choice was remembered before the question; whoever stayed would have created in the wrong
  newsletter.

## 2026-12-24 – Sending and sender: time per mail, completion, numbers, selection (card 250EDFA8)

- **Decision:** within a round, the start time plus the time elapsed since counts for every mail (`RoundClock`):
  send time, lock, retry, pauses and limits. **Reason:** a round may take hours.
- **Decision:** paused without an open delivery counts as finished. **Reason:** there is nothing to resume.
- **Decision:** deleted failed recipients remain as a count in the report (`failed_deleted`), without address.
  **Reason:** the numbers add up, the deleted address does not come back.
- **Decision:** if the selected sender becomes the default, the selection is dropped; the newsletter then follows the
  default. **Reason:** as when choosing: choosing the default means following it. Without migration.
- **Not built anew:** "signature after a domain change" (finding 3 in sending) has been fixed since 0.26.3 (commit
  3da60bcf).

## 2026-12-24 – The cooling-off period speaks of attempts, not of mails (card 56DAEE03, rework)

- **Decision:** history, message and assistant justify the cooling-off period with „zwischen zwei Versuchen liegen
  mindestens 15 Minuten“ (at most 5 attempts in 24 hours) and say „Jetzt geht keine Bestätigungs-Mail raus“
  instead of „keine weitere“. Replaces the wording of 13.12. (card C7D02F07).
- **Decision:** if the mail fails after „Adresse ändern“ for an unconfirmed address, the message names the possible
  waiting time („frühestens 15 Minuten nach dem letzten Versuch“).
- **Reason:** the limit counts every attempt, also a failed one. The old sentences presupposed a sent mail
  that then never existed. A neutral sentence is right in both cases and needs no new state.

## 2026-12-24 – HIG findings in the Laborglas look: the envelope grows with the subject (card 68614D67)

- **Decision:** in „Entwürfe“ and „Versände“ the envelope shows the whole subject and gets taller for a long subject;
  replaces the cut after two lines from the template. The envelope of the overview stays, the subject is beside it there.
  **Reason:** finding K3 of the accepted HIG review (FF25E07D) still applies.

## 2026-12-24 – Symbol per newsletter on all reader pages (card F687B460)

- **Decision:** the symbol is an image from „Medien“ (`mandanten.symbol_media_id`, like the logo), no storage place of
  its own. It is served scaled down as `/favicon.ico` (32), `/apple-touch-icon.png` (180, white background),
  `/symbol-192.png`, `/symbol-512.png` and `/site.webmanifest`, on the own domain at the root, on the
  system address under `/c/<kennung>/` (at the root for the first newsletter).
- **Decision:** without an own image: initial letter on the accent colour (accepted concept, review 985D51EF).
  Letter and name on the home screen come from the sender name that readers see on the pages, not from the
  internal name of the newsletter (the first is called „Standard“); without a sender from the internal name.
  It is drawn from a few strokes, without a font file and without a new dependency.
- **Decision:** the references in the page head are set by one place for all HTML responses except administration and
  assistant sign-in (`reader_symbol::head_links`). **Reason:** no new reader page can forget the symbol.
- **Changes** the stipulation of 14.12. only in that `/favicon.ico` at the root now delivers the newsletter's
  symbol. The administration's mark stays under `/admin/icon/`.
- **State of the interface:** the card „Symbol“ is in the settings as a component of its own (`SymbolCard.svelte`);
  the section „Branding“ (card 792E646C) was not yet in `main` at build time. It takes over the card.

## 2026-12-24 – Preview when sharing links (OpenGraph, card 6E3E358F)

- **Decision:** title, description and image belong to the newsletter (`mandanten`), like logo and contact data, and
  are in „Einstellungen“ as well as in `newsletter_settings(_save)`. **Reason:** one place per detail, no second page.
- **Decision:** the server writes the details into the head of the page; the signup page carries its own, every
  other reader page only name and logo, without `og:url`. **Reason:** preview services execute no JavaScript, and a
  personal link must pass on neither address nor token.
- **Decision:** without own details name and logo, no description (card). If the first newsletter is still called
  „Standard“ (internal default name), the sender name stands there. Images and `og:url` use the newsletter's
  address; with a connection via the website (SDK) that of the system, because only there are the pages and files.

## 2026-12-24 – Settings in categories, own branding (card 792E646C)

Built according to the design accepted on 22.12. (review 985D51EF).
- **Five categories** instead of the card's six: „Schutz“ is already the separate page „Schutz vor Bots“; a second
  place for it would otherwise exist twice. „Zuweisen“ and „Aussehen der Verwaltung“ are only seen by whoever manages
  all newsletters.
- **Website connection „Zuweisen“** is only under „Zuweisen“, no longer additionally at the connection.
- **Heading, introduction, button and consent** were taken over by the page editor (card E2A85267, meanwhile on
  main). „Anmeldung“ refers there („Anmeldeseite bearbeiten“) and only keeps the subject that is on the
  confirmation page and in the welcome mail. The preview under „Branding“ therefore shows default texts.
- **Symbol per newsletter** (card F687B460, meanwhile on main) is under „Branding“ and continues to save on its own,
  immediately on choosing; „Zurücksetzen“ takes it along.
- **Preview when sharing links** (card 6E3E358F, meanwhile on main) is under „Branding“ and is saved with the
  category: it is part of the appearance per newsletter. „Zurücksetzen“ leaves its texts in place.
- **Font** is a choice of three fonts that are available everywhere without loading (system font or Arial,
  Georgia, Verdana): mail programs load no foreign fonts.
- **A hard-to-read colour** is not rejected, but used darkened as before; the page says so.
- **Categories have addresses of their own** (`/admin/settings/branding` …); the earlier anchors (`#logo`, `#contact`
  …) lead there. Permissions unchanged.

## 2026-12-24 – The proof per sign-up is kept (cards 1F1EAA95, 069805FA, 378860DB, B707C666)

- **Decision:** the consent text is on the sign-up (`abos.consent_wording`); before an earlier sign-up is
  overwritten, its proof moves to `consent_history`. **Reason:** on the contact there was only one text and one
  sign-up, a second or renewed sign-up overwrote the earlier proof.
- **Decision:** an unsent confirmation mail from the form goes into the existing queue
  (`confirmation_queue`), now per contact, tag and newsletter. **Reason:** no second retry way.

## 2026-12-24 – Permissions in the assistant as in the administration (bug hunt permissions, F2 and F3)

- **Decision:** `tag_setzen`, which only unsubscribes from the newsletter (`reason: unwanted`, without `all`), needs
  `kontakte.abmelden` instead of `kontakte.aendern`; everything else stays. **Reason:** the same action, the same
  permission.
- **Decision:** name, description and permissions of a role are saved in one transaction. **Reason:** a
  rejected change must not change anything halfway.

## 2026-12-24 – Way back and update (bug hunt update, findings 2 to 4)

- **Decision:** `mandanten.default_global_mailserver_id` is written along with the sender choice;
  `server_choice_seen` remembers what this version has written. A differing value comes from the previous version after
  a rollback and applies (view `customer_senders`, migration 0085). **Reason:** no trigger (needs special rights with
  some databases) and no startup run.
- **Decision:** at startup only those who have neither membership nor own permissions are still assigned to the first
  newsletter. **Reason:** otherwise a removed person with access via a newsletter group came back.

## 2026-12-24 – Signup page as a page of „Mails an Leser“ (card E2A85267)

- **Decision:** the signup page is a page kind (`page_signup`) like the other reader pages, with the form
  as a block of its own that exists exactly once. The text fields in the settings and on the assistant
  (`customer_save`) are dropped. **Reason:** every feature exactly once (Lino 22.12.).
- **Decision:** the note „Die Abmeldung ist jederzeit …“ is fixed. The proof stores the published
  sentence including the note; if the shown sentence differs, the page is reloaded. **Reason:** only what the person
  has read may be stored.
- **Decision:** with several public lists on one page the fixed consent sentence stays. **Reason:** a
  sentence of its own per list does not fit a common checkbox.
- **Decision:** migration 0090 takes over only own texts; the old columns stay. **Reason:** way back to the
  previous version.

## 2026-12-24 – Protection against bots: number of harder challenges and console output (card 77D0D146)

- **Decision:** the program counts „Schwerer“ itself: an issued challenge with more bits than the entry's level
  (`harder` in the daily numbers). The core's counters per cause cannot be added up, because a challenge
  can have several causes. Challenges are counted, not people.
- **Decision:** the number is shown per entry, where accepted and rejected are shown. All website forms with
  Torwache share one entry (one sitekey); nothing of it counts per individual form.
- **Decision:** the console output is created without a change to the core: `src/debug_console.js` wraps the
  delivered widget script and gives it its own `fetch` and `Worker`. Whether to write, the script asks per
  sitekey (`/protection/v1/debug`), so that failed fetches are in the console too; the script itself stays the same
  for everyone and cacheable. Without the switch nothing is written. Replaces the open item `data-debug`
  of the same day (card 91DB21BA).

## 2026-12-24 – Own colour of the administration in the Laborglas look (card 68614D67)

- **Decision:** without an own colour the orange of the template stays. If a colour is chosen under „Aussehen der
  Verwaltung“, it colours the main buttons; an own logo replaces the mark at the top of the menu.
  **Reason:** the setting from card 792E646C is not to become ineffective with the new look.

## 2026-12-24 – Removed people stay removed, „+all“ in every spelling (cards 5B6CE6C3, 64499A35, 74B184FD, 46338C0F)

- **Finding:** the errors of the four cards were fixed with cards 250EDFA8 and 01B89E03. Two remnants remained:
  whoever loses the last role via a group (also by deleting the group) or manages all newsletters and is removed from
  the only one was back at the first after the next start. A „+ALL“ in upper case showed green.
- **Decision:** `users.placed` (migration 0092) remembers who already had access once or was created by this
  version. Only rows with 0 (an image from before the customer separation does not write the column) are assigned to
  the first newsletter at startup. **Reason:** the assumption of 16.12. ("only those from a rollback are without a
  row") has not been true since the groups. **Rejected:** inferring from the audit log (deleted after the retention
  period) or assigning only with exactly one newsletter (changes the way back).

## 2026-12-24 – Immediate saving for the symbol and preselection of the protection (follow-up to card F687B460)

- **Decision:** the card „Symbol“ (now under „Branding“) continues to save on choosing and says so itself.
  **Reason:** acceptance f-be3ef5f8, finding 3: nothing showed that it saves without „Speichern“.
- **Decision:** the page „Formulare“ loads the state of the bot protection together with the forms; only then is there
  „Neues Formular“. **Reason:** whoever clicked immediately got „Kein Bot-Schutz“ instead of „Torwache“ preselected
  (red CI run 51549886386).

## 2026-12-24 – Settings: rework after the acceptance (card 792E646C)

- **Decision:** the symbol is a field in Branding (after the logos) and is saved with „Speichern“; the
  separate card with immediate saving is dropped. **Reason:** one save per category, as in the accepted design.
- **Decision:** removing and resetting ask in a dialog with its own buttons; „Entfernen“ for the
  look of the administration only applies with „Speichern“. **Reason:** no silent loss.
- **Decision:** the preview of signup page and mail comes from the server, with the details not yet saved,
  and saves nothing. **Reason:** it should show what readers see, without rebuilding the page a second time.
- **Decision:** the address in emails expands in the card „Eigene Website und Adresse“ with „Ändern“.
  **Reason:** one save per category and only one highlighted button.
- This makes the line „Die Karte ‚Symbol‘ speichert weiter beim Wählen“ (F687B460) obsolete: the symbol no longer
  saves immediately, the note about it is dropped.

## 2026-12-24 – Release 1.0.0 prepared: one number, draft until Lino says yes (card 43D0909A)

- **Decision (Lino):** the new look appears as 1.0.0, before that it goes into no 0.x. The state stays a draft PR until
  0.29.0 is released and Lino has accepted the images.
- **Decision:** `Cargo.toml`, the frontend package and the newest section of the changelog carry the same number;
  `tests/version.rs` checks this. From 1.0.0 every release also includes the new number in `Cargo.toml`.
  **Reason:** `Cargo.toml` had been at 0.1.0 until then, so the program never named its release number.
- **Decision:** in the changelog the so far unreleased points are under `[0.29.0]`, above it `[1.0.0]`; both dates
  („noch nicht veröffentlicht“) are entered at the respective release.
- **Decision:** the release text is in the repo as `docs/releases/1.0.0.md` with small images
  (`docs/bilder/release-1.0.0/`), not as a draft release on GitHub. **Reason:** this way it can be viewed in the PR, and
  nothing can be published by accident.
- **Decision:** the interface gets no display of the version number for this. **Reason:** it shows none so far, and the
  release is only to bring the existing places to 1.0.0.

## 2026-12-24 – Logo and symbol of the administration from „Medien“ (card 7CEE93AC)

- **Decision:** „Aussehen der Verwaltung“ uses the same building block for logo and symbol as „Branding“ (choose or upload
  in the dialog). On „Speichern“ an own, downscaled copy is stored in `admin_branding`, not a reference to „Medien“.
  **Reason:** media belong to one newsletter, this look applies to all; the image stays when it is deleted there, and it
  can also be fetched before sign-in.
- **Decision:** the server only takes an image from „Medien“ of the selected newsletter (in the assistant
  `logo_media_id`/`symbol_media_id` with `newsletter`). **Reason:** the same rule as for branding; the selection also only
  shows these images.

## 2026-12-25 – Rejections by website, form and step (card 3D2D4F65, draft B)

- **Decision:** counting happens in the torwache core (`Store::add_rejections`, torwache PR 78), the newsletter stores in
  `signup_guard_rejections`. Changes the decision from 77D0D146 to count nothing per individual form (proposal B4).
  **Reason:** draft B is accepted; the counting is to be the same for all users of the core.
- **Decision:** at most 20 website names per newsletter and day, the rest as „weitere“ (B5). The limit sits in the
  newsletter, the core keeps 50 per intake. **Reason:** the name can be chosen freely and must not fill the table.
- **Decision:** the code for the website carries `data-form`. An identifier that no form of the newsletter has is never
  shown („Unbekanntes Formular“). **Reason:** it comes from the caller.
- **Decision:** „Diese Website erlauben“ uses the existing saving of „Formulare und Seiten“, no write path of its own.
  **Reason:** one place for permissions, checks and log.

## 2026-12-25 – 1.0.0 is released (card 43D0909A)

- **Decision (Lino, review 43DB31B4):** 1.0.0 goes out, without the draft note, dated 25.12. The release text on GitHub is
  `docs/releases/1.0.0.md`; it links the images via the tag `v1.0.0`.
  **Reason:** a release page does not show relative image paths.
- **Decision:** later work on the interface (HIG corrections, PR 366; statistics, PR 368) does not belong in 1.0.0.
  **Reason:** the state without them is what was accepted.

## 2026-12-25 – „Text ändern“ for inserted HTML under „Mails an Leser“ (card 106CCA0B)

- **Decision:** inserted mails under „Mails an Leser“ get the same tab „Text ändern“ as drafts and
  open in it. Reader pages stay with „Gestalten“: they have no inserted HTML, and the decision of 22.12.
  (BDCDE5EA) exempts blocks on pages. Whether pages should get the tab anyway is a question with the Brain.
- **Decision:** `campaigns/text-edit` with `reader_mail` requires the permission `newsletter.verwalten` instead of
  `versand.bearbeiten`. **Reason:** otherwise whoever may maintain the mails to readers got a rejection; the call only
  computes on the HTML sent along.

## 2026-12-25 – „Domains & Website“: address in emails and website connection move (card 5F17216F)

- **Decision (accepted by Lino 20.12., concept E056A6B6):** own menu item `/domains-and-website` after
  „Mailserver“. In „Einstellungen“ → „Anmeldung“ only a sentence with a link remains. Replaces "The address in emails
  expands in the card ‚Eigene Website und Adresse‘" (792E646C of 24.12.).
- **Decision:** the menu item appears with `kunde.verwalten`. The concept also names `mailserver.verwalten`, "each
  card only with its permission" and "in the menu only with at least one card": both current cards need
  `kunde.verwalten`. **Reason:** with only `mailserver.verwalten` the page would be empty; the permission is added with
  the domain cards. Whoever may only view no longer sees the two cards (previously read-only in „Einstellungen“).
- **Decision:** the page reads via `GET /admin/api/link-address/manage` with `kunde.verwalten`;
  `GET /admin/api/link-address` (page „Formulare“) stays with `kontakte.lesen`. **Reason:** the permission to change
  is enough for the page, and every route has exactly one permission (`jede_route_genau_ein_recht`).
- **Decision:** the assistant sets the address now only with `link_address_set`; `newsletter_settings_save` rejects
  `link_mode`, `link_host`, `link_url` with this note. **Reason:** every feature exactly once (Lino 22.12.), as
  in the interface.

## 2026-12-25 – Code in English: module by module, interfaces last (card 94EAB215)

- **Decision:** every step translates one module (file name, types, functions, comments, tests) without
  change of behaviour, one PR per step. Unchanged for now: field names that are database columns or JSON fields,
  database tables, permission names (`kontakte.lesen` …), action names in the audit log, the marker `// nl-frei:` and
  all German user texts. They follow in steps of their own, database only via migration with a test against old data,
  interfaces with the old names as aliases.
- **Reason:** old links, embedded forms and old MCP names must never break (card 94EAB215).

## 2026-12-25 – Deviations from the server template (card 1A36B495)

The server template brings files and secrets for services that this program does not have or solves differently. No
empty files are created just for the check. What operators need of it is in
[BETRIEB.md](BETRIEB.md#differences-from-the-server-template).

Storage and board:

- Abweichung ADR: decisions are collected in this file (decision of 4.12.), no second folder `docs/adr/`.
- Abweichung TODOLINO: public repo; `.todolino.json` would name the identifier of an internal planning project.

Stack additions and guides:

- Abweichung VORLAGE-STACK[configs]: no check script needed as a config, the readiness check is built into the program.
- Abweichung VORLAGE-DATEI[deploy/swarm/stack.anthropic.yaml]: the Claude key is entered in the administration („Server“) and stored encrypted in the database.
- Abweichung VORLAGE-DATEI[deploy/swarm/stack.github.yaml]: the program has no GitHub connection.
- Abweichung VORLAGE-DATEI[deploy/swarm/stack.mail.yaml]: mail servers including password are created in the administration („Mailserver“), not in the stack.
- Abweichung VORLAGE-DATEI[deploy/swarm/stack.openai.yaml]: the program does not use OpenAI.
- Abweichung VORLAGE-DATEI[deploy/swarm/stack.pinned.yaml]: `deploy/swarm/stack.node.yaml` serves the same purpose (preferred node).
- Abweichung VORLAGE-DATEI[deploy/swarm/stack.push.yaml]: there is no app and no push notifications.
- Abweichung VORLAGE-DATEI[deploy/swarm/stack.s3.yaml]: images and media are in the database; there is no S3 storage.
- Abweichung VORLAGE-DATEI[deploy/swarm/stack.settings-previous.yaml]: the old key during rotation is bound in by `deploy/swarm/stack.schluessel-alt.yaml`.
- Abweichung VORLAGE-DATEI[deploy/swarm/stack.settings.yaml]: the key is mandatory and is therefore already in `deploy/swarm/stack.yaml`.
- Abweichung VORLAGE-DATEI[docs/GITHUB-APP-EINRICHTUNG.md]: without a GitHub connection there is nothing to set up.

Secrets:

- Abweichung VORLAGE-SECRET[bootstrap_token]: the first person is created via `admin.sh` (link for setting up a passkey), without a start secret.
- Abweichung VORLAGE-SECRET[anthropic_key]: the Claude key is encrypted in the database (administration „Server“).
- Abweichung VORLAGE-SECRET[github_app_key]: no GitHub connection.
- Abweichung VORLAGE-SECRET[github_app_client_secret]: no GitHub connection.
- Abweichung VORLAGE-SECRET[smtp_password]: the password is stored encrypted per mail server in the database (administration „Mailserver“).
- Abweichung VORLAGE-SECRET[openai_key]: OpenAI is not used.
- Abweichung VORLAGE-SECRET[apns_key]: no push notifications.
- Abweichung VORLAGE-SECRET[s3_access_key]: no S3 storage.
- Abweichung VORLAGE-SECRET[s3_secret_key]: no S3 storage.
- Abweichung VORLAGE-SECRET[settings_key_previous]: is called `<STACK>_encryption_key_old` here and only exists during a key rotation.
- Abweichung VORLAGE-SECRET[settings_key]: is called `<STACK>_encryption_key` here.

## 2026-12-22 – Simplifying writing and sending: proposal first, then build (card BB05585F)

- **Decision:** For overview, draft and send there is at first only the count, the table and the draft pictures
  (`docs/konzept/write-send-simplify.md`). Building starts only after Lino's yes; no function is dropped. **Reason:**
  the card's order and “picture first, then build” (Lino 22.12.). The proposal is not yet accepted.

## 2026-12-25 – Proposal for writing and sending after the second review (card BB05585F)

- **Decision (proposal only, not built):** With a started draft, „Weiterschreiben“ is the main button of the overview.
  On the phone, after the test mail, the send block with the code is above the mail, without a fixed bar. **Reason:**
  the most likely action is highlighted; a fixed bar with code and time choice covered up to 237 px of the page.
- **Decision (after the acceptance):** Without a right, whatever one may view stays visible; only the buttons are
  missing. „Anhalten“ stays a secondary button. The verb is „senden“ everywhere, „zugestellt“ still means arrival. On
  the desktop the column is centred (880 px at most). **Reason:** do not restrict visibility unasked; do not highlight
  the unusual action.

## 2026-12-25 – Proposal for writing and sending accepted (card BB05585F)

- **Decision:** Lino accepted step 1 (review B16BEA0E, state f34feede). The proposal in
  `docs/konzept/write-send-simplify.md` is the template for the rebuild; nothing is changed in the app yet.
  **Reason:** acceptance by Lino; replaces the note “not yet accepted” of 22.12.

## 2026-12-25 – Assistant: reply when unsubscribing and missing reason (card 31BF1392)

- **Decision:** after unsubscribing, `tag_setzen` replies with a sentence of address, newsletter and consequence; with
  `all` and with unknown addresses that is stated too. The only newsletter without a name of its own is just called
  „Newsletter“ in it. **Reason:** the reply was only the name of the newsletter.
- **Decision:** after removal as „falsch zugeordnet“ `tag_setzen` also replies with such a sentence. When removing a tag
  the reply stays the name of the tag. **Reason:** the question for the reason offers „falsch zugeordnet“ itself
  (acceptance of the card, 25.12.).
- **Decision:** if the reason is missing when removing from the newsletter, whoever may unsubscribe **or** change hears
  that; whoever may do neither still gets the permission message. **Reason:** without a reason it is not yet certain
  which permission is needed. The permissions for removing itself do not change (decision of 24.12.).

## 2026-12-25 – Editor: keep the draft number when leaving (card 7908D20B)

- **Decision:** the draft page remembers its own number instead of reading it from the address when it saves.
- **Reason:** when the page is left, the address already belongs to the next page. The last save went to
  `campaigns/undefined` and the last input was lost without any hint (bug hunt with test data).

## 2026-12-25 – English rewrite: comments and docs done, what stays German (card 94EAB215)
- **Decision:** All code comments and repository documents are English. Deliberately German: texts users and operators
  see (UI, mails, script output, `--help` headers printed from script comments, `.env.example`,
  `deploy/proxy/nginx.conf.example`, changelog entries), applied migrations, quoted UI and user wording, recorded
  program output.
- **Reason:** `update.sh` prints changelog entries to operators and recognises known entries by their first line.
  sqlx stores a checksum per applied migration; a changed comment would stop installed versions from starting.

## 2026-12-25 – PR 369 waits for the release of 1.0.0 (card 3D2D4F65)

- **Decision:** PR 369 is not merged yet; `main` is worked in so that it is ready. **Reason:** the branch builds on the
  unreleased 1.0.0 (draft PR 362); a merge would bring that into `main` and out as the `latest` image. The accepted
  review C7E66ABB says so too.
- **Decision:** for the menu the shadow from `main` applies for “there is more”, in the colours of the new bar; the thin
  line from 1.0.0 is dropped. **Reason:** one indicator instead of two; `main` is the newer state.

## 2026-12-25 – 1.0.0 contains what is on `main` by now (card 43D0909A)

- **Decision:** before the release `main` is brought into the release state; „Domains & Website“, „Text ändern“ for
  inserted HTML and the clear reply when unsubscribing thereby belong to 1.0.0. **Reason:** the release is built from
  `main`, and these changes are already accepted and merged there.

## 2026-12-25 – Update from old states: role names and pre-check (card 0D38D658)

- **Decision:** whether two role names are equal is decided during the conversion by the database, not by the program.
  Equal for the database and same permissions: one role; different permissions: suffix as before. **Reason:** the unique
  key distinguishes neither accents nor „ß“/„ss“; the update otherwise aborted every time.
- **Decision:** as long as migration 0062 is still pending, the pre-check does not count confirmed tag signups as “only
  preregistered” (the same condition as 0062). **Reason:** the pre-check runs before the migrations and refused updates
  from 0.20.0 or older, although 0062 makes these people subscribers (decision of 21.12.).

## 2026-12-25 – Info mail also without a tag, can be switched off (card E81257AE, question A6ADBFB4)

- **Decision (Lino 25.12., „Ja, soll aber optional einstellbar sein“):** signup page, signup via the own website and forms
  without a tag send subscribed people „Sie sind bereits angemeldet“. Switchable per newsletter
  (`mandanten.already_subscribed_mail`, migration 0095, default on).
- **Forms with a tag** keep sending the mail always: it says that the topic has been added.
- **Switch under „Einstellungen“ → „Anmeldung“**, beside „Anmeldeseite“ and „Bestätigungs-Mail“, not on the page of the
  mail. **Reason:** it controls what a signup triggers; a switch on the mail page would look as if it also applied to
  forms with a tag. `signup_mails.enabled` therefore stays for the welcome mail alone.
- **One counter:** at most one info mail per address in 24 hours, shared with the tag forms (`notify_log`, kind
  `already`). When switched off, nothing is counted.
- **Only if everything chosen is already subscribed:** if something new is added, the usual way applies without an info
  mail.

## 2026-12-25 – Entwürfe als Kacheln oder Liste (Karte CB582188)

- **Entschieden (Lino, 20.12., Konzept `konzept/draft-gallery.md`, Branch `brain/124ce641-concepts`):** Umschalter
  Kacheln/Liste, die Wahl merkt sich der Browser; Kacheln nur für Entwürfe.
- **Die kleine Vorschau lädt gar nichts nach,** auch keine eigenen Bilder der Installation: Bilder stehen als graue Fläche
  mit Bild-Zeichen da, in der Größe des Bildes (26.12.: der Server ersetzt die Bildquelle, ein Ersatz per
  Stylesheet verzerrte Bilder mit `height:auto` und verdeckte die Mail; 25.12., Abnahme: kein Symbol für ein kaputtes Bild und keine Beschreibung). Grund: Wortlaut der Karte („ohne nachgeladene Inhalte“); wer die Liste ansieht, soll keinem
  fremden Server etwas verraten.
- **„Geändert von“** kommt aus dem, was am Entwurf schon steht (`edited_at`, `edited_by`). Ohne Person (älterer Entwurf,
  Befehlszeile) steht nur „Geändert“ mit dem Zeitpunkt.
- **Filter** nach Betreff, Stand und „Geändert von“; eine neue Suche beendet die Auswahl, damit nichts Unsichtbares
  gelöscht wird. Höchstens 24 Vorschauen auf einmal, dann „Mehr laden“.

## 2026-12-26 – „Text ändern“ zeigt eine breite Mail auch am Rechner ganz (Karte 106CCA0B)

## 2026-12-26 – „Text ändern“ shows a wide mail completely on the computer too (card 106CCA0B)

Decision: if an inserted mail is wider than the space in the editor (fixed columns), it is also shrunk as a whole in
„Rechner“ width instead of being pushed sideways, as already on the phone (C67540B4) and in the comparison when
converting. Reason: acceptance f-aba5b177: at 1280 pixels window width the line ended in the middle of a word, without a
visible scrollbar.

## 2026-12-25 – HTML piece: a pointer to „Text ändern“ instead of a second way to type (card A9B8D71C)

- **State:** both points of the card were already built: since BDCDE5EA „Text ändern“ also changes the words and links in
  HTML pieces, and since build 5 the note „In Bausteine umwandeln …“ sits there and not under „HTML“.
- **Decision:** no typing on the „Gestalten“ surface and no second button. The settings of a clicked HTML piece name
  „Text ändern“ in one sentence. **Reason:** „same tab, no second way“ (22.12.); until now whoever clicked the piece
  saw only the code and did not find the way.
- The browser test `e2e/text-edit.mjs` now also changes text in an HTML piece.

## 2026-12-26 – No release without a click-through report (card CDB61E53)

- **Decision:** before every release with a visible change `e2e/ui-check/` clicks through the administration in
  Chromium, Firefox and WebKit at 390, 768, 1024, 1440 and 1920 px, light and dark; another agent than the builder
  looks at the pictures. The report is committed as `docs/releases/ui-check/vX.Y.Z.json`. `image.yml` checks it
  first on a release tag: missing, incomplete, open findings or a changed `frontend/` or `src/` stop the release.
  **Reason:** Lino found 14 defects in 1.0.0 within minutes, and Firefox never ran in CI.
- **Findings are candidates:** the rules flag, the reviewer decides (`false_alarm` or `accepted`, each with a
  reason). The program never closes a finding by itself.
- **The full matrix runs in GitHub Actions** (public repository, 15 jobs side by side), not on the Mac.

## 2026-12-26 – Project page on GitHub Pages (card F911E714)

- **Decision:** the project page is the static folder `site/` (the draft Lino approved on 26.12.), published by
  `pages.yml` to GitHub Pages; no generator, fonts and pictures as own files, nothing from other hosts. An English
  version may follow. **Reason:** Lino 26.12. 00:28: “Yes, both pages may go online like this.”
- **Open:** the page names AGPLv3 (Lino 23.12./25.12.), `LICENSE`, `Cargo.toml` and README still say MIT until the
  licence change (card FB3851BF) is done. `sdk/php` stays MIT.

## 2026-12-26 – Three test levels (card DCDF05FC, order L-c7c1)

- **Decision:** `scripts/test_level.py` picks docs, small or full from the changed files; only the job
  `test-scope (<level>)` counts. Template: db-manager PR 23. **Reason:** Lino 25.12.: not an hour of tests for every
  small thing.
- **Small is a short list** (browser suites, display-only components, operator texts, `CHANGELOG.md`, `site/`); every
  other source file is full. **Reason:** most of `src/` reaches sign-in, rights, deleting or mail sending; “unclear is
  full”. Extend the list case by case.
- **`latest` only after a full run:** it is no longer set by the image build alone. `test_level.py latest` runs after
  the build (`image.yml`) and after the full run (`ci.yml`); the later one finds both. It never moves to an older
  commit. **Consequence:** after a small change `latest` follows with the nightly run.
- **Every commit of `main` gets its own run** (concurrency group per commit); otherwise the next push drops a
  waiting full run and the tested state is lost.
- **Pull requests of the project page** are tested by the job `site` in `ci.yml`, no longer by `pages.yml`.
- Replaces “There are no schedules” (card 5974F6C5): `nightly.yml` is the only one.

## 2026-12-26 – Hover and wide-gamut colours (card 13A8087A, review of f-231c545d)

- Hovered main buttons get darker, not lighter (`--action-hover`): white stays readable (WCAG 1.4.3). An own colour keeps using `--akzent-hover`.
- The wide-gamut block overrides red and green for the light view only; the dark view keeps its brighter values.

## 2026-12-26 – Pages of the interface run their own browser suites (card DCDF05FC, order f-52c2673d)

- **Decision:** `INTERFACE` in `scripts/test_level.py` maps files under `frontend/src/verwaltung` to the browser suites
  that test them; extends “Small is a short list” above. **Reason:** Lino 26.12. 20:17: changes to the interface alone
  (PRs 387 and 407) ran the full suite.
- **A delete or send button on a mapped page does not make it full** when the page's own suite uses it (media,
  templates, tags, draft view); the server code and the dedicated delete, release and schedule dialogs stay full.
- **`api.svelte.ts` stays full** although PR 387 changed it: it carries session, sign-out and every request. A change
  set like PR 387 is small only without it.
- **The shared button and `src/oauth.css` count as colour files** (PR 407 changed only colours there): layout and
  `ui-fixes`. The layout check runs in Chromium only, `ui-fixes` in all three engines.
- **`ai-assist.mjs` joins the full run:** it was in none of the four parts, so not even the nightly run started it.

## 2026-12-27 – A mapped page runs every suite that clicks its actions (card DCDF05FC, acceptance of f-52c2673d)

- **Decision:** the draft view also runs `draft-selection` (delete), `editability` (resume), `assign`, `templates`,
  `mail-editor` and `text-edit`; forms also run `tags` (publish, delete) and `assign`. `CLICKED_BY` in
  `scripts/test-test-level.py` names the suite for each such action, and the job `level` runs these tests.
  **Reason:** the acceptance found that deleting a draft and deleting or publishing a form ran small and green without
  a click on the button. **Consequence:** a change to the draft view starts nine browser jobs side by side.

## 2026-12-25 – PDFs in „Medien“ (Karte 72C5B292)

- **Entscheidung:** PDFs liegen in derselben Ablage wie Bilder (Tabelle `media`, keine Migration), unverändert, höchstens
  15 MB, erkannt am Dateianfang `%PDF-`. Breite und Höhe sind 0. **Grund:** ein Ort und ein Weg für alle Dateien.
- **Keine Seitenzahl auf der Kachel.** Die meisten PDFs verpacken ihre Seitenliste komprimiert; ohne PDF-Bibliothek wäre
  die Zahl oft falsch oder fehlte (die Karte verlangt sie nur, „wenn leicht zu bekommen“).
- **Nie Anhang, nie Bild:** Bild-Baustein, Logo, Symbol und Link-Vorschau nehmen kein PDF, auch ein von Hand
  geschriebenes `cid:` hängt keines an.
- **Ersetzen nur gleiche Art** (PDF durch PDF, Bild durch Bild). **Grund:** Der Link endet auf die Dateiart und steht in
  verschickten Mails.
- **Im Entwurf steht die System-Adresse** (Feld `url`), beim Versand wird daraus die Adresse des Newsletters, wie bei
  Bildern.
- **Website-Weg:** `?action=photo` bleibt auch für PDFs (ältere Kopien der Bibliothek kennen den Typ schon);
  `newsletter.php` nennt zusätzlich den Dateinamen `document.pdf`.

## 2026-12-27 – Words typed under „Text ändern“ are not lost on a page switch (card 2FFF9A4A, order f-46a93395)

- **Decision:** a draft stores them (the editor hands the pending apply to the page, which saves after it); pages saved
  by their button only (paused send, mails to readers) ask before leaving. Until then the state reads „Noch nicht
  gespeichert“. **Reason:** acceptance of 27.12.: the text reached the draft 0.5 s after the last key and was lost
  without a word when the page was left before.

## 2026-12-27 – AGPL-3.0 and a short README (card 0A54BE44, order f-10531e4f)

- **Decision (Lino 25.12., L-7993):** the program is AGPL-3.0-or-later; `sdk/php` stays MIT and carries its own
  `LICENSE`, also in the download from the administration. Releases up to 1.0.0 stay MIT. This closes the open point of
  the project page entry (cards F911E714, FB3851BF).
- **Decision:** `README.md` is the short English entry page, `README.de.md` its German twin; the former README is
  `docs/HANDBUCH.md`, and `tests/deploy_abgleich.rs` compares the settings against it. **Reason:** Lino 25.12.: make
  the project easier to find and understand on GitHub.
- **Decision:** the pictures of the README are in `docs/bilder/readme/`, taken with `make release-images` after the
  colour change of card 13A8087A.

## 2026-12-25 – Arrange the overview per person (card 09E7441E)

- **Decision (concept 10, accepted by Lino on 12-20):** Each person arranges their overview per newsletter themselves
  (table `overview_layouts`, endpoint `overview/layout`, MCP `overview_layout`). Until the first change the default
  applies, which looks as before. Warnings and „Noch offen“ are no tiles and stay on top.
- **Decision:** Every change is saved at once; „Fertig“ only leaves the arranging. **Reason:** The concept says so
  („Anordnung nicht gespeichert“, „Erneut versuchen“, the view stays as dragged).
- **Decision:** The send tiles, „Letzter Versand“ too, exist only with the right to see campaigns. **Reason:** Concept:
  no send tiles without the right. Before, the card „Letzter Versand“ was there without it.
- **Decision:** Sizes are limited per tile (figures S/M, charts, last send and log M/L). **Reason:** In the other sizes
  the content would be unreadable or empty.
- **Decision:** Phones and touch devices get ↑ ↓; with a mouse from 1024 px there is a grip for dragging, which also
  takes the arrow keys.
- **Decision:** `overview_layout` needs the assistant's right to send (it changes something); the tool only acts for the
  signed-in person, never over stdio.
- **Decision:** The own arrangement is not written to the audit log. **Reason:** It only changes the own view.

## 2026-12-26 – „Text ändern“ for reader pages too (card 106CCA0B)

- **Decision (Lino 26.12. 10:53: „Ja, Seiten bekommen auch „Text ändern““):** pages under „Mails an Leser“ get the
  same tab, through the block way of BDCDE5EA (`campaigns/text-edit` with `blocks`). Replaces “Reader pages stay with
  „Gestalten““ of 25.12. and “not the reader pages” of 22.12. Pages still open in „Gestalten“, like block mails.
- **The frame shows the blocks as „Gestalten“ does** (the white card), not the page in its reader frame; that stays
  the preview beside or behind the editor. **Reason:** the reader page runs on a policy and markup of its own, and a
  second way of marking places would be a second solution.
- **The title is a field above the content in this tab too.** **Reason:** it is the largest text of the page and is
  not a block.
- **Signup form:** its four texts (label, placeholder in the field, consent, button) can be typed; the box to tick and
  the sentence about unsubscribing are the program's (`data-text-fixed`, never a place). The limits of the block
  settings apply.
- A page has no text version: nothing is synced and no note about it appears.

## 2026-12-27 – Emptied places under „Text ändern“ (card 106CCA0B, order f-7e4a3526)

- **Decision:** a place emptied keeps a marked, dashed spot that can be tapped and typed into again. A field the block
  cannot be without (label, consent and button of the signup form, button label) says so and names no way to
  „Gestalten“, which refuses it empty as well. **Reason:** acceptance f-c6639e90: the message led into a dead end.
- **Decision:** a changed page title stands in the list of changes with its own „Zurücknehmen“; it goes back to what
  the page loaded with.

## 2026-12-26 – Phone: no bar at the bottom (card 6623D0B7)

Changes the “Framework” decision of the lab glass look (card E8A95BD2): the four main areas are no longer at the bottom
on a phone.

- **Decision (Lino 26.12.):** the phone has „Menü“ in the top bar and nothing at the bottom; the tablet keeps the four
  buttons in the top bar. Nothing reserves room for a bar any more, the selection bar sticks to the lower edge.
  **Reason:** Lino: “The tab bar can actually go, it doubles the menu bar” („Die tableiste kann eigentlich weg weil die
  sich mit der Menüleiste doppelt“).
- **Cause of the pale list over the bar (1.0.0, iPhone):** page changes then ran as a View Transition. Its picture of the
  new page is painted above the whole document, so also above the bars, and faded in from transparent. Replaced after
  1.0.0 by an animation of the live content (card 13A8087A), which stays below the top bar. Reproduced on 26.12. with
  the 1.0.0 interface in Chromium, page change held half-way: pale list over the bottom bar (headless WebKit does not
  photograph the new page during a transition; not checked on a real iPhone). The fade-in of loaded content
  (`inhalt-ein`) only makes a stacking context inside the content and is not the cause; `e2e/phone-menu.mjs` holds both
  animations half-way and checks that the top bar, the selection bar and a dialog stay on top. No View Transitions again
  without that check on an iPhone.

## 2026-12-27 – Findings of the UI check before 1.1.0 (card 6623D0B7)

- **Decision:** buttons that delete have a red label at rest, not only under the pointer; the fill stays for the
  hover. **Reason:** on a phone there is no pointer, so “Endgültig löschen” looked like any other button.
- **Decision:** names, senders and addresses in lists wrap instead of ending in “…”. **Reason:** the cut part was
  the only place that showed it.

## 2026-12-26 – Returned confirmation mails (card 82918C5C)

- **Own table `confirmation_mails`** (migration 0097): one row per confirmation mail with a random mark, address and
  server. „Unzustellbar“ is derived from it (the latest mail to the stored address failed, no confirmation since),
  not stored as a status. Reason: sending again, changing the address and confirming lift it by themselves.
- **Status stays** (`pending`, `unsubscribed`). The „unbestätigt“ filter and tile leave undeliverable ones out, as
  „angemeldet“ already does.
- **Subscribers are not marked** by a confirmation mail (new address, another newsletter): their newsletters arrive.
  The page shows the failure next to the open new address.
- **Refused at once** only counts when the answer names mailbox or domain (5.1.x, 5.4.4, „user unknown“ …). Reason:
  any other 5xx of our own mail server (relaying, policy) would mark every address. A returned mail counts for every
  final reason; delays (4.x) and a full mailbox never.
- **Mails sent before** this change carry no mark and cannot be matched; sending again is needed.

## 2026-12-27 – Returned confirmation mails: acceptance findings (card 82918C5C, order f-5abe2528)

- **One rule for answer and stored state:** a refusal at once reads „unzustellbar“ only when it names mailbox or
  domain; any other 5xx is a failed send („ließ sich nicht verschicken“), as before this card. Reason: the answer
  and the page contradicted each other on „Relay access denied“.
- **Advice follows the reason:** „check the spelling“ only for a missing mailbox or domain.
- **Unsubscribed stays visible:** an unsubscribed address with a returned resubscribe mail is „unzustellbar“, the list
  adds „abgemeldet“, the page offers no send or change step and says nothing is to do.
- **Migration number 0097**, since 0096 is taken by `overview_layouts`.

## 2026-12-26 – Recipient status as a coloured symbol (card 30C890BF)

- **Decision (Lino 26.12., draft approved without changes):** the address list shows only a symbol per status
  (Lucide): subscribed `circle-check` green, unconfirmed `clock` yellow (darker in the light view, replaces the
  yellow dot), undeliverable `mail-x` red, unsubscribed `circle-minus`, cleaned `ban`, no newsletter `tag` grey.
  The word shows beside it on hover, tap and keyboard focus and is read as „Status: …“; the status filter and the
  page of one address show symbol and word. MCP and download keep words. **Reason:** Lino wants an icon with status
  colours instead of the word; the filter is where the symbols are learned.
- **Target 44×44 px** with negative margins, so the row keeps its height (changed 27.12.: the first 44×36 failed the
  touch-target check of the layout suite). Colours only as `--status-*` in `tokens.css`.
- **Phone card:** the link lies over the whole card instead of wrapping it, so the symbol is its own button.

## 2026-12-27 – Status symbols: merge with main and card AFC6A363 (card 30C890BF, order f-b2a37cec)

- **Decision:** an undeliverable address that also unsubscribed shows both symbols (`mail-x`, `circle-minus`) in the
  list; the word reads „unzustellbar · abgemeldet“. **Reason:** keeps “Unsubscribed stays visible” (card 82918C5C)
  without writing a word into the narrow column.
- **Decision:** `status-marks.ts`, `StatusIcon.svelte` and the tokens `--status-*` are the shared building block card
  AFC6A363 (status colours on the other pages) builds on; it extends them, it does not add a second set. The rule
  there fits already: green = fine, yellow = waits, red = failed, grey = ended or not needed; the colour sits on the
  symbol, the word stays in text colour.

## 2026-12-25 – Gespeicherte Ansichten der Empfängerliste (Karte 7E4452B8, Konzept 8)

- **Rechte:** Wer Empfänger sehen darf (`kontakte.lesen`), speichert Ansichten, auch für alle. Ändern und löschen darf,
  wer sie angelegt hat, bei geteilten auch, wer den Newsletter verwaltet (`kunde.verwalten`). „Nur für mich“ stellt nur
  die anlegende Person ein, sonst verschwände eine Ansicht bei jemandem, der sie nicht mehr sieht. **Grund:** Konzept 8
  und Karte („Geteilte Ansichten ändern nur Personen mit dem passenden Recht“).
- **Eine Regel für Oberfläche und Assistent** (`src/saved_views.rs`). Eine private Ansicht sieht niemand sonst, auch
  nicht, wer verwaltet. Ins Protokoll kommen nur Änderungen an geteilten Ansichten.
- **Was eine Ansicht merkt:** Suche und Filter. Die Auswahl aus einem Entwurf nicht: Sie gehört zu diesem Entwurf. Eine
  Ansicht mit Adressgruppe oder Herkunft sieht nur, wer Empfänger aller Newsletter lesen darf. Gelöschte Tags fallen
  wie bei einem Link weg, mit Hinweis.
- **Menü:** „Ansicht: …“ neben „+ Filter“, als Fenster (am Handy von unten). Gespeichert wird nur dort.
  Die Trefferzahl wird beim Öffnen gezählt, deshalb höchstens 50 Ansichten je Person.
- **Speichern von der Seite aus:** Ist gefiltert und noch nicht gespeichert, steht neben der Auswahl „Als Ansicht
  speichern“ (Konzept Bild 8.1, Abnahme 25.12.). Der Link öffnet dasselbe Fenster mit dem Namensfeld.
- **Überschreiben** fragt nach, sagt bei geteilten Ansichten „für alle“ und lässt sich im Fenster zurücknehmen. Grund:
  Sonst ersetzt ein Klick den Filter aller ohne Rückweg.
- **Liste als Spalte** (`saved_views.list`): Weitere Listen kommen ohne neue Tabelle dazu; bisher nur `recipients`.

## 2026-12-28 – Saved views: migration renumbered (card 7E4452B8)

- **Decision:** `saved_views` is migration 0098. **Reason:** main took 0095 to 0097 (release 1.1.0) in the meantime;
  whoever merges last renumbers. Additive as before.

## 2026-12-28 – One gliding switch, the whole tile opens a person (cards 74E701E6, C95EBAF9)

- **Switch:** „Personen/Rollen“ uses the shared `.segmented` switch, which is only as wide as its entries. Its marker
  is drawn by `segmented.ts` and glides from the old entry to the new one; the other users of `.segmented` (chart
  range, tile size) get the same. Switching the view no longer rebuilds or slides the page (`viewsOf`), and the focus
  stays on the switch. **Reason (Lino, 28.12.):** the bar ran across the whole page and the movement was not
  understandable.
- **Person tile:** the link on the name covers the whole tile; the button „Bearbeiten“ is gone, a chevron shows that
  the tile opens. **Reason (Lino, 28.12.):** one way in, and it is the tile. The address on the tile can no longer be
  selected with the mouse; it can be on the person's page.

## 2026-12-28 – Invite an unconfirmed address again (card FA47360C)

- **Decision:** „Bestätigungs-Mail erneut senden“ is on the page of every address that waits for a confirmation, exactly
  once: in the header, or in the „unzustellbar“ box when a mail came back. It takes the existing way of „Empfänger
  hinzufügen“ (same right `kontakte.anlegen`, same pause, same question before the mail); MCP does it with `contact_add`.
  **Reason:** the card; the button existed only after a returned mail, and a second way of sending would need its own limits.
- **Decision:** Several newsletters: the mail goes to the newsletter the address waits for, also when it is confirmed
  at another one. With two or more waiting ones the page asks which. Unsubscribed and excluded addresses get no button.

## 2026-12-27 – Shared status labels in the administration (card AFC6A363)

- The DNS check stores advisory findings separately so the sender list and the detail show the same status on reload.
  The existing status fields and words for MCP stay compatible. Older stored checks get the distinction when run again.
- A completed send is green. When a send has failed deliveries and none succeeded, the list and the report say
  „gescheitert“ in red. A completed send with successful and failed deliveries still names the failures separately.
- A ready bot-protection entry is green, an entry explicitly without protection red, and an unused or unconfigured
  entry grey. Spam advice is yellow because it calls for review. A draft, an archived newsletter and a disabled reader
  mail are grey. („A draft“ means a newsletter draft. Corrected on 29.12.: see the entry of card E0F04C3A at the end.)

## 2026-12-28 – Status review on current main (card AFC6A363)

- Sender DNS warnings now use migration 0099. Saved views already use 0098 on main.
- A missing optional MX record is grey. The row still explains that replies cannot be received and shows the entry to add.
- On the person page the status by the name carries the colour. The explanation and the effect on roles use ordinary text.

## 2026-12-28 – Converting keeps the look (card 1D3EA1A9)

Replaces the parts of „2026-12-21 – Convert a foreign mail into blocks“ that let the appearance differ and kept
columns as HTML pieces.

- **Decision:** Blocks carry their look (font, size, colours, boxes with background, border and corners, spacing,
  columns) as optional values; new blocks `schedule` and `page` (colour around the mail, card, width). Only fixed
  choices, numbers and `#rrggbb`. A block without a look renders exactly as before. **Reason:** Lino 25.12. (the card);
  free CSS would bring foreign markup back.
- **Decision:** Fixed rules convert first. Claude only at the button „Mit Claude nachbauen“, with the note that the
  content goes to Claude. The answer is taken only as checked blocks: no HTML, no own images, every kept piece exactly
  once, same visible words and link targets; otherwise it is refused and not counted. **Reason:** the card.
- **Still an HTML piece:** numbered lists, images that are not from „Medien“, hidden preview text and everything the
  rules cannot read safely.
- **Decision (after the acceptance check):** A mail that names no font or surface keeps what a mail program shows: serif
  words in black, blue links, lines close together, no grey surface and no white card; a mail without a card fills up
  to 900 px. Every converted mail therefore carries „Aussehen der ganzen Mail“. **Reason:** the house look made these
  mails visibly different.
- **Decision:** The link colour of the whole mail comes from the first link in the text that can be read on the card
  (contrast 3 : 1), never from a button. **Reason:** a link added later must not be white on white.
- **Decision:** Of the rules for narrow screens only the inner spacing of boxes is carried over (up to 480 px); the
  dialog says so when the mail has such rules. **Known limit:** other phone rules (such as columns under each other)
  are not.
- **Known limit:** Space beside a kept HTML piece that came from `cellspacing` is lost (builder mails of Mailchimp).
- **Decision:** The footer of every newsletter brings its own white surface and link colour. **Reason:** below a dark
  mail the unsubscribe link could not be read (WCAG 1.4.3).
- **Editor:** In a mail with its own look the lines between blocks take no room, so the spacing is that of the mail;
  „+ Baustein“ floats over the seam (on touch devices above the chosen block only).
- **Editor:** The canvas draws one block at a time; a box around several columns is drawn once around the row. In the
  sent mail the box is one element.

## 2026-12-28 – Status symbols as in the approved draft (card 30C890BF, acceptance of f-b2a37cec)

- **Decision:** 20 px symbols, the word in a dark bubble with light text, and on a phone the symbol left of the address
  in its own column, as in the draft Lino approved without changes. **Reason:** the first build differed in these three
  places without a decision, and on a phone the second symbol lay on the text beside it.
- The column is as wide for two symbols as for one. The page of one address shows both symbols too.

The shared icon keeps the approved 20 px default. Compact labels elsewhere pass their size explicitly. The recipient
detail renders both symbols if the address unsubscribed and is undeliverable.

## 2026-12-24 – Statistics "simple" or "simple and detailed" per person: server and MCP (card 52DE217A)

- **Decision:** The level belongs to the person (`users.statistics_level`), not to the newsletter. **Reason:** the card
  says "per person"; two levels for one person would be hard to explain.
- **Decision:** Whoever exists at the update has "simple and detailed". People newly added in the administration or by
  the assistant start with "simple", people created on the command line with "simple and detailed". **Reason:** existing
  people keep what they see; whoever sets up the installation is not cut back.
- **Decision:** "Detailed" is courses, reasons, websites and forms: the series of the overview and, for bot protection,
  single days, reasons and the split by way and form. "Simple" gets: whether protection runs, accepted and rejected in
  30 days and the warnings. The settings of the page stay over MCP, they are no statistics. **Reason:** card "goal";
  important warnings apply to both.
- **Decision:** Whoever may change a person's name may change their level; nobody changes their own.

## 2026-12-25 – Statistics levels: interface after draft B (card 52DE217A)

- **Decision:** "Simple" shows "Bitte prüfen" when attempts from websites that are not allowed came in; it speaks of
  "Anmeldeversuche". **Reason:** the guard counts a foreign website already when the challenge is fetched.
- **Decision:** With both levels, "Websites ansehen" switches to "detailed". With "simple" only there is no button, only
  the sentence to tell the person who looks after the forms. **Reason:** accepted draft (B6).
- **Decision:** The send report in "simple" names no addresses and reasons, also over server and assistant. Pause,
  resume, planning and all warnings about a send stay. **Reason:** draft B; a running send must be stoppable.
- **Decision:** The browser remembers the chosen view; whoever has both starts with "detailed". The server enforces the
  right itself.
- **Decision:** On a person's page "Statistiken" is a card of its own; "Verlauf" starts below and may be scrolled.

## 2026-12-28 – Statistics levels merged with main 1.1.0 (card 52DE217A)

- **Decision:** The migration was `0099_statistics_level` at that time. **Reason:** main took 0094 to 0098 in the meantime.
- **Decision:** The customisable overview tiles belong to the detailed view. "Simple" keeps its sentences and has no
  "Anpassen"; the stored arrangement stays untouched. **Reason:** tiles are charts and figures with their own
  arrangement, "simple" is a few numbers in whole sentences.
- **Decision:** The list behind "Websites ansehen" (where rejections happened: website, form, step) is refused to a
  person with "simple", on the server and over MCP. **Reason:** websites and forms are "detailed"; review 90B2AF1F.
- **Decision:** On statistics pages below 1280 px wide the header actions stand under the description. **Reason:** with
  "Anpassen" from main they no longer fit beside heading and switch and wrapped unevenly on a tablet.
- **Decision:** After main took 0099 (sender DNS warnings) the statistics migration is `0100_statistics_level`.

## 2026-12-29 – Click-through report of 1.1.1 (card A5655F6A)

- **Decision:** A contact sheet counts as seen when it differs by at most 50 pixels (any channel by more than 32) from
  the same-named sheet of the reviewed 1.1.0 run or of an earlier attempt of the 1.1.1 run. All other sheets were opened
  by reviewer agents, checked against their transcripts. The report names both numbers. **Reason:** the rule already
  used for 1.1.0; most differences between runs are ports and times of day.
- **Decision:** Findings that match one of the 1.1.0 report keep its assessment. Small layout points without loss of
  content are accepted as follow-ups and do not hold back the release. **Reason:** the release only contains accepted
  changes; a fix would need another full click-through run of about two hours.
- **Decision:** 1.1.1 is released although the search field on "Empfänger" shrinks to about 80 px at 1024 px with a
  filter set (saved views, new in this release); it is fixed in 1.1.2. **Reason:** search still works and the other
  widths are fine; a fix before the release would need a new click-through run and a new full CI, about three hours.
  Reported to the brain before the release.

## 2026-12-24 – Beim Start wird niemand mehr einem Newsletter zugeordnet (Karte 5B6CE6C3)

- **Befund:** Migration 0092 markiert nur Personen mit Zugang. Wer vor dem Update den letzten Zugang verloren hatte,
  trug derselbe Start noch beim ersten Newsletter ein.
- **Entscheidung:** Der Nachzug beim Start entfällt; der Start setzt nur noch `users.placed = 1` (für einen Rückweg auf
  0.29.0). Ersetzt die Einträge vom 16.12. („Mitgliedschaften“) und vom 24.12. (Nachzug bei `placed = 0`).
- **Grund:** Der Nachzug galt Abbildern vor der Kundentrennung (älter als v0.3.0). Unterstützt ist der Rückweg erst ab
  v0.12.0, und diese Abbilder legen die Mitgliedschaft selbst an.
- **Grenze:** Schon wieder Eingetragene sind von gewollten Mitgliedern ohne Rolle nicht zu unterscheiden und bleiben,
  (aus der Liste nur über einen zweiten Newsletter und „Entfernen“ beim ersten). Ein Rückweg auf 0.28.0 oder älter trägt
  wie bisher nach.

## 2026-12-25 – Vorlagen-Werkzeuge nehmen `newsletter`; geprüfte Rechte-Fälle (Karte DD214C80)

- **Entscheidung:** `template_save`, `template_list`, `template_rename`, `template_delete` und
  `draft_create_from_template` führen `newsletter` in ihrem Schema wie die übrigen Werkzeuge eines Newsletters.
  `tests/rechte.rs` verlangt das für jedes neue Werkzeug; Ausnahmen sind namentlich die Werkzeuge der Installation.
  **Grund:** Die Ablehnung bat um `newsletter`, das Schema bot es nicht an.
- **So gewollt, nach der Fehlersuche unverändert:** Mailserver und Absender gehören der Installation (wer
  `mailserver.verwalten` hat, sieht, prüft und weist zu; Zugangsdaten bleiben verborgen, 20./21.12.), Rollen gelten
  für die Installation und ihre Namen sind sichtbar (22.12.), das Aussehen der Verwaltung liest jede Anmeldung.
  **Grund:** frühere Entscheidungen; keine Daten eines anderen Newsletters.

## 2026-12-24 – Formular-Skript vom Newsletter-Server, noch nicht sichtbar (Karte 656D40E8)

- **Entscheidung:** `GET /embed/v1.js` (bis zum 29.12. `/forms/v1.js`, nie veröffentlicht) richtet jedes `form.nl-form` ein, dessen `action` auf `…/api/ways/…`
  desselben Servers zeigt, auch nachträglich eingefügte. Die Verwaltung zeigt weiter den bisherigen Schnipsel; er
  ist Byte für Byte unverändert. **Grund:** Linos Ja zum Entwurf fehlt noch; Schnellspur baut nur den unsichtbaren Teil.
- **Entscheidung:** Skript und Schnipsel entstehen aus denselben Bausteinen (`src/ways.rs`). **Grund:** eine Quelle für
  Prüfungen, Meldungen und Bot-Prüfung.
- **Entscheidung:** Ein Formular mit `id="nl-<Kennung>"` und eigenem Skript (alter Schnipsel) fasst das Server-Skript
  nicht an. **Grund:** sonst ginge jede Anmeldung zweimal raus.
- **Versionswechsel:** Der Pfad trägt den Vertrag mit dem Formular-Markup. Korrekturen ändern `v1.js`; was altes
  Markup nicht vertragen kann, bekommt einen neuen Pfad, `v1.js` bleibt.
- **Zwischenspeicher:** `Cache-Control: public, max-age=300` mit `ETag`. **Grund:** Korrekturen wirken nach Minuten,
  ein unverändertes Skript kostet danach nur eine leere `304`-Antwort. Kein `integrity`-Attribut im Schnipsel, sonst
  bräche jede Korrektur das Skript.
- **Content-Security-Policy der Website:** `script-src` und `connect-src` mit der Newsletter-Adresse; für die
  Stil-Attribute des Formulars wie bisher `style-src 'unsafe-inline'`. `'unsafe-inline'` für Skripte braucht der neue
  Weg nicht (Browser-Test). Mit Turnstile zusätzlich die Adressen von Cloudflare.
- **Ladefehler (offen für den Entwurf):** Lädt das Skript nicht, schickt der Browser das Formular selbst an den
  Server, und der antwortet heute mit einer technischen Fehlermeldung (JSON); gespeichert wird nichts. Was Leser dann
  sehen sollen, ist sichtbar und wird mit dem Entwurf entschieden.
- **PHP-Variante:** bleibt unverändert; ihre Kennung steht im PHP-Code und hat kein `action`. Ob sie das Server-Skript
  bekommt, gehört in den Entwurf.

## 2026-12-24 – Turnstile und eigene Prüfung auf einer Seite (Karte 656D40E8, Abnahme)

- **Entscheidung:** Ohne Turnstile-Formular und ohne Cloudflares Skript behält das Schutz-Skript den Namen
  `window.turnstile`. Mit Turnstile auf der Seite verleiht es ihn für 200 ms und entfernt dann sein `<script>`-Element;
  das Server-Skript nimmt nie den eigenen Schutz als Turnstile. **Grund:** Turnstile-Formulare brauchen den Namen
  frei, sonst schicken sie die Antwort der falschen Prüfung. Schnipsel mit eigenem Schutz von vor dem 21.12. (bis
  v0.21) lesen ihn direkt nach dem Laden des Skripts (oder alle 50 ms, während es lädt); ein später benutzter lädt
  das Skript selbst noch einmal und bekommt den Namen wieder. Test mit der Ausgabe des damaligen Generators
  (`e2e/fixtures/old-check-embed.html`).
- **Grenze:** Benutzt ein Leser auf derselben Seite zuerst das Turnstile-Formular und danach einen Schnipsel von vor
  dem 21.12., bekommt dieser Cloudflares Prüfung und meldet nicht an; erst neu laden und ihn zuerst benutzen hilft.
  Zwischen zwei alten Schnipseln war das schon vor dieser Änderung so (beide teilen `window.nlCheck`); der Server
  kann es nicht beheben, weil der alte Schnipsel dann gar kein Skript mehr abruft. Abhilfe: Schnipsel neu kopieren.
- **Entscheidung:** „Statuszeile zeigen“ findet das Formular auch über `action`. **Grund:** der kurze Schnipsel hat
  keine `id`.

## 2026-12-29 – Formular-HTML bearbeiten (Karte 656D40E8, Teil 1)

Grundlage: Entwurf A, von Lino am 24.12. angenommen, Fragen A1–A7 nach Vorschlag. Schnittstellen: `docs/form-templates.md`.

- **Entscheidung:** Die Website bekommt zwei Zeilen und fragt bei jedem Aufruf nach den Feldern. **Grund:** Änderungen
  sollen ohne neues Einfügen erscheinen. Die Antwort ist eine Liste geprüfter Teile, kein HTML; das Skript baut sie
  einzeln auf. So kann auch ein Fehler in der Prüfung keinen Text als Code auf eine Website bringen.
- **Entscheidung:** Erlaubt ist nur, was in den Listen von `src/form_html.rs` steht; alles andere wird mit Satz und Zeile
  abgelehnt statt still entfernt. **Grund:** Wer das HTML schreibt, soll sehen, was nicht geht. Geprüft wird bei jeder
  Vorschau, beim Veröffentlichen und bei jeder Auslieferung; besteht eine gespeicherte Fassung eine spätere, strengere
  Prüfung nicht mehr, gilt die nächste (eigenes HTML, Vorlage des Newsletters, mitgelieferte Vorlage).
- **Entscheidung:** Entwürfe werden gespeichert, wie sie getippt sind, auch mit Fehlern. **Grund:** automatisches
  Speichern darf beim Tippen nichts verlieren.
- **Entscheidung:** „Felder auf der Website“ bleibt der ganze Code wie bisher, Zeichen für Zeichen (Test mit der Ausgabe
  von main). Bestehende Formulare bleiben dabei, bis jemand sie umstellt; Standard der Schnittstelle ist weiter
  `website`, die Oberfläche schlägt bei neuen Formularen das System vor. PHP-Formulare haben kein HTML im System.
- **Entscheidung:** Eigenes Recht `forms.edit_html`. Beim Update bekommt es, wer Rollen verwalten darf. **Grund (A4):** Wer
  Formulare verwaltet, darf nicht automatisch ändern, was auf der Website steht.
- **Entscheidung:** Für das Aussehen der Vorschau liest der Server nur `https`-Seiten der eingetragenen Websites, nie
  interne Adressen, auch nicht, wenn interne Mailserver erlaubt sind. **Grund (A2):** Die Adresse trägt eine Person ein,
  die keinen Zugang zum internen Netz haben muss.
- **Entscheidung:** Der Zustand „Gesendet“ der Vorschau zeigt, was Leser wirklich sehen: Die Felder bleiben, darunter steht
  „Danke! …“. Das weicht vom Bild im Entwurf ab, das nur die Zeile zeigt.
- **Entscheidung:** Der Pfad heißt `/embed/v1.js`. **Grund:** Skript und Felder liegen so unter einem gemeinsamen Pfad.
- **Grenze:** Schriften der Website können in der Vorschau fehlen; was eine Seite per Skript nachlädt, auch.
- **Lädt das Skript nicht:** Der Browser schickt ein Formular selbst ab; die Antwort ist jetzt eine Seite mit
  verständlichem Text und dem Weg zur Anmeldeseite. Gespeichert wird nichts. Der Ersatztext im neuen Code ist ein Link zur
  Anmeldeseite, sonst ein Satz.

### Aus der unabhängigen Sicherheitsprüfung vor dem Merge

Bericht: `docs/security/form-templates-20261229.md`.

- **Entscheidung:** Der HTML-Leser hält höchstens 256 offene Elemente; tiefere bleiben auf dieser Ebene. **Grund:** Eine sehr
  tief verschachtelte Seite beendete sonst das ganze Programm und kostete viel Zeit. Gilt auch für eingefügte Mails.
- **Entscheidung:** Das Formular bekommt `contain: paint`. **Grund:** Auch mit erlaubten Stil-Angaben oder Klassen der Website
  ließ sich die Seite mit einem Link überdecken; eine Liste von Stil-Angaben kann das nicht verhindern.
- **Entscheidung:** Der Einwilligungssatz trägt selbst kein `style`: im `<label>` stehen nur Kästchen und Satz, direkt
  nebeneinander, dazu einfache Auszeichnungen wie `<strong>`. Um ihn herum erlaubt `style` nur Rahmen, Textausrichtung, eine Breite ab 320px und
  Abstände (links und rechts zusammen höchstens 160px). Alles Weitere geht nur über Klassen im CSS der Website. Das System
  legt den Satz über alles andere im Formular. **Grund:** Der Satz gilt als gelesen; eine längere Liste erlaubter Angaben
  ließ sich in der Prüfung mehrmals umgehen. **Grenze:** Das erschwert das Verstecken, verhindert es aber nicht: Klassen
  der Website und Flächen in der Farbe der Schrift können es weiter. Von Lino am 29.12. angenommen.
- **Entscheidung:** Alle veröffentlichten Fassungen bleiben gespeichert, bis das Formular gelöscht wird; die letzten 30
  stehen zur Auswahl. **Grund:** Nur so ist später belegbar, welches Formular Leser bei ihrer Einwilligung gesehen haben.
- **Entscheidung:** Veröffentlichen und Zurückstellen verlangen den Stand, den die Person gesehen hat, auch per MCP.
- **Unverändert:** Die Datenschutz-Adresse des Newsletters darf wie bisher `http://` sein. **Grund:** Der Link steht so auch im
  bisherigen Code; ihn wegzulassen wäre schlechter für Leser.

## 2026-12-29 – Confirmation mail: every part is a block, no fixed frame (card C8BCAEE4)

Lino: „Ich will einfach nur diese Mail bearbeiten können.“ Step 1 covers only the signup confirmation mail.

- Opened in the editor, the mail shows logo, texts, button and the fixed lines (link fallback, reason, contact, legal)
  as blocks. There is no choice between "this mail" and "all mails", and the fixed frame of card F5B8A6DB is off for
  this mail; all other mails and pages keep it.
- An empty logo or line block takes its content from the settings, so later changes there still arrive. Typing into a
  block or picking a picture detaches that block; a button puts it back.
- A mail nobody edited goes out byte for byte as before.
- A text version that was written by hand stays; reason, contact and legal lines are appended to it, as before,
  unless it already has its own signature line ("-- ").
- Impressum and Datenschutz may be removed: the editor warns, it does not block. The confirmation link stays required.
- Not covered: a confirmation mail with its own HTML or plain text only, and the other reader mails (step 2).

## 2026-12-29 – Pending change and „geht gerade nicht raus“ are red badges again (card E0F04C3A)

- **Decision:** on „Mails an Leser“, „Änderung noch nicht übernommen“ and „geht gerade nicht raus“ are solid red badges
  with white text (`--alert`), as in 1.1.0. „ausgeschaltet“ and newsletter drafts stay grey with their symbol.
  **Reason:** Lino, 29.12.: „Warum hat das wieder Farbe verloren?“ Card AFC6A363 had read „a draft is grey“ as covering
  a reader mail with an unapplied change too; it was meant for newsletter drafts only. This replaces that part of
  „Shared status labels in the administration“.
- **Decision:** a test that secures a visible requirement of Lino is not rewritten to a new state; a conflict is asked
  about. A `critical-not-red` finding of the UI check is dismissed only with a decision of Lino (`lino_decision`,
  enforced by `scripts/release-gate.mjs`). **Reason:** both the test and the finding were changed to fit the grey, so
  nothing stopped it before the release.

## 2026-12-29 – „Gestalten“ zeigt den Rahmen der fertigen Mail (Karte F5B8A6DB)

- **Entscheidung:** Der Server liefert zu jeder Mail und Seite an Leser `frame` (Logo, Fuß-Absätze, Schrift) aus
  denselben Funktionen, die Versand und Leserseite nutzen; die Arbeitsfläche zeigt ihn fest um die Bausteine.
  **Grund:** eine zweite Nachbildung im Frontend würde von der fertigen Mail abweichen.
- **Auch die Seiten** (Anmeldeseite bis „Link abgelaufen“) bekamen den Rahmen. **Grund:** dort fehlte dasselbe.
- **Die Arbeitsfläche bleibt in der dunklen Verwaltung hell,** wie bisher; die dunkle Fassung zeigt die Vorschau.
  **Grund:** Die Bausteine werden seit jeher hell gezeichnet; nur den Rahmen dunkel zu färben, passte nicht dazu.
- **„Aussehen der ganzen Mail“ gibt es bei Mails an Leser nicht mehr,** die Fläche färbt nichts davon ein.
  **Grund:** Die versendete Mail übernahm dieses Aussehen nie; die Fläche zeigt, was rausgeht.

## 2026-12-29 – Simple overview as tiles (card FBC41CA2)

- **Decision:** six tiles from the tile of the detailed overview plus the last send; no charts, no arranging. Approved by
  Lino on 29.12.; it replaces the sentences of card 52DE217A on the overview only (send report and bot protection stay).
- **Number equals list:** „Empfänger“ includes subscribers whose last mail did not arrive, so it opens the new status
  filter `on_list`, not „Angemeldet“ (which leaves them out). „Neu dabei“ opens `joined_from=<day>`, counted by the same
  rule as the overview (confirmed, else signed up, else created; UTC). „Alle Adressen“ is every contact once.
- **Detailed overview unchanged:** its tile „Angemeldet“ still counts undeliverable subscribers while its list leaves
  them out; to be decided separately.

## 2026-12-28 – Write, check, send: one next step per page (card BB05585F)

Built as in `docs/konzept/write-send-simplify.md` (accepted 25.12., review B16BEA0E). Where the concept was silent or
had to give way:

- **Send column:** before the test mail it offers only „Test-Mail an mich“; code, time and „Senden“ appear afterwards.
  **Reason:** the concept, one next step.
- **Phone:** before the test mail its button stays at the lower edge. It is the action of this page, not a navigation bar
  (those stay gone, card 6623D0B7).
- **Below 1280 px** the draft shows the mail first and the send steps below it. This replaces „Versand at the top“
  (19.12.) and the order of card 43D0909A. **Reason:** the concept, first the mail.
- **Compact editor in drafts only:** blocks are added with „+ Baustein“; dragging from the list of blocks is gone
  there. A new draft offers three starts first. Mails to readers keep the old editor. **Reason:** fewer controls.
- **„⋯“** holds what is needed seldom (other views of the mail, width, full screen, AI help, keeping a version, history,
  converting a pasted mail). Nothing was removed. „Gespeichert“ stands in the head, who saved and when in „⋯“.
- **„Zahlen und Verlauf anzeigen“** on the overview is closed on every visit; the choice is not remembered.
- **Words:** „senden/gesendet“ instead of „versenden/verschickt/freigeben“ on the way to a sent newsletter; the pages
  keep the name „Versände“. A finished send reads „fertig gesendet“.
- **Report of a send:** one column that scrolls inside itself, the preview of the mail folded until the send is done.
- **Warnings on the overview** stand only when there is one; the line „Keine Hinweise“ is gone (concept). This replaces
  its placeholder role of card 23B1B90B: when a warning arrives after loading, the cards move down by that line once.
  `e2e/laden-sprung.mjs` reports this case instead of failing on it.

## 2026-12-29 – Card view and the newer pages of main together (card BB05585F, merge)

- **Overview:** „Einfach“ shows the six tiles of card FBC41CA2 (approved 29.12.), with the started newsletter above them;
  „Ausführlich“ shows the cards of BB05585F with the figures folded. **Reason:** the newer approval decides the simple
  view; both keep the next step („Neuen Newsletter schreiben“, „Weiterschreiben“) on top.
- **Report of a send:** one column as built for BB05585F; „Einfach“ shows the sentences of card 52DE217A there, without
  the preview. Words stay „senden/gesendet“, also on the simple pages.

## 2026-12-27 – Domain cards with their DNS entries (card 3E4351D2)

- **Where uses come from:** the table `domains` holds only what was added by hand (the three purposes) and the last
  result. Uses follow from the newsletter's sender, the address in mails, forms and earlier addresses in mails, so a
  used domain appears by itself and disappears again with its use. **Reason:** nothing can drift apart (concept 12).
- **One check:** the cards call the same DNS check as „Absender“ (`mail_check`, for a sender's domain
  `senders::check_dns`, which also stores the sender's state). New there: the CNAME for the address in mails, a look
  whether a website's name exists, and the **counter-check**: a random name under `.test` must come back empty,
  otherwise every entry counts as „nicht geprüft“. Not `.invalid`: the resolver library answers that without asking.
- **Right:** the domain cards need `mailserver.verwalten`, address and website connection keep `kunde.verwalten`; the
  menu item appears with either (concept question 3: each card only with its right).
- **Daily check in its own task** (every 10 minutes it takes the domains not checked for 24 hours), not inside the send
  run as the concept says. **Reason:** a silent name server must never hold up sending; same pattern as the bounces.
- **The DNS list stands only under „Domains & Website“** (Lino, 29.12., replaces 21.12.: „Ja, mach.“). „Absender“ keeps
  the state (in order, missing, wrong, not checked) and a link to the card of the domain (`?domain=`). A domain without
  a card (sender of another newsletter) opens „Domain hinzufügen“ already filled in; nothing is added by a link alone.
- **So the card names everything:** every DKIM name of every sender of the domain; SPF, DMARC and MX once, taken from
  another sender only when that one still needs something there. An entry that is not needed offers nothing to copy.
- **No dead link:** the link shows only with `mailserver.verwalten`. „Absender“ itself needs the same right, so today
  nobody sees the state without the link.
- **The cards scroll inside the page** (`.page-scroll`, rule of card CF59EC27): with domain cards the page is longer
  than a laptop screen; title and „Domain hinzufügen“ stay in place. The layout test caught it.

## 2026-12-29 – Signature per sender domain (card E91A311F) and finishing the domain cards

- **E91A311F is built, not rebuilt:** the own signature came with CE415332, the return address with A4F0A6C5. Added
  is the test `dm_each_sender_domain_is_signed_with_its_own_key`: two sender domains, each added, entered and sent
  from, each signature with its own `d=` and valid only with its own key.
- **The key stays with the sender** (decision of 21.12.), not one key per domain. **Reason:** a sender belongs to one
  domain, so every domain already has its own key; two senders of one domain have two entries (`nl<id>`), which DKIM
  allows. No second place for keys.
- **The domain cards use the shared status symbols** („Status überall als Symbol mit Wort“, 1.1.1).


## 2026-12-29 – A tag proof only settles a form entry of a subscriber (card C4B59ABC)

- **Decision:** a form with a tag answers without a mail only for a confirmed subscriber. Somebody who holds the tag
  with its proof but has no subscription (status „ohne“: newsletter removed as set by mistake, or tag moved to another
  newsletter) signs up again and gets the confirmation mail; a form without confirmation mail enters them at once, like
  a new address. **Reason:** the entry showed „Danke“ and did nothing, against the decision of 21.12. that a tag form
  signs up to the newsletter.

- **Wording:** every form, with a tag or without, says „Ja, ich möchte den Newsletter erhalten. Ich kann mich
  jederzeit abmelden.“ next to the box, and that sentence is the stored proof (acceptance 2026-12-29: the tag
  form's old sentence did not name the newsletter). Embed codes already on a website keep the old sentence until
  they are inserted again.

## 2026-12-26 – Domain check of new addresses (card 103686A2)

- **Rule:** MX, otherwise A or AAAA (RFC 5321). Refused only when DNS says so clearly: the domain does not exist, a
  null MX (RFC 7505), or neither MX nor address. Anything else (timeout after 2 s, server failure, refused) accepts.
  The mailbox is never asked about. **Reason:** the check must never keep a real signup out.
- **Reserved names:** `.test` is never asked about. **Reason:** it is never in public DNS (RFC 6761), and the smoke and
  update runs of the released image sign up `example.test` addresses.
- **Limits:** answers are remembered per domain (accepted 10 min, refused 1 min, unclear 30 s), at most 16 questions at
  once; an import uses at most 8 of them and 20 s in total and counts what it could not ask about.
- **Import:** the affected rows are listed in the trial run and imported all the same. **Reason:** they are confirmed
  addresses of another system; the card asks to show them, not to drop them. Only rows that would be subscribed.
- **Where the hint stands:** reader pages and embed codes keep their one message line below the button (762A1AFE); the
  field is marked and gets the cursor. In the administration it stands under the field. **Decided 2026-12-29
  (brain):** 762A1AFE is Lino's literal wish; „direkt am Feld“ in the card is wording, not a quote.
- **Not covered:** sign-in addresses of people in the administration, test recipients, addresses of senders.
- **Tests:** the E2E build asks only the fake DNS of `NEWSLETTER_DNS_SERVER` and without it nothing.

## 2026-12-29 – The confirmation link confirms by itself (card 8C22F95F)

Decision (Lino): opening the link in the mail confirms. The page runs the signup protection invisibly and then
submits; the button remains only without JavaScript and when the check does not pass or cannot be reached. The check
on this page runs for every customer, whatever the switch for the signup forms says. Fetching the address still
changes nothing. No additional waiting time after sending. The consent proof records `check` or `button`.
Reason: the second click bothered readers; scanners in company mailboxes open links and must not sign anyone up.

On this page a browser that reports itself as automated is refused (the protection alone only makes the puzzle harder
for it). Measured with Chromium driven by Playwright (`e2e/confirm-link.mjs`):

| What opens the link | Result |
| --- | --- |
| Fetches the address, runs no JavaScript | not confirmed |
| Headless Chromium as it is | not confirmed, button shown |
| Driven browser with `navigator.webdriver`, ordinary user agent | not confirmed, button shown |
| Headless user agent, `navigator.webdriver` hidden | not confirmed, button shown |
| Driven browser that hides both | **confirmed** |
| Program that blocks the check and presses the button | **confirmed** |
| Browser without JavaScript, page only opened | not confirmed, button shown |

So the check stops scanners that only fetch or that run an undisguised automated browser. It does not stop one that
disguises itself as a person, or one that presses buttons (as with the button before). Not measured: real mail
security products, and Firefox or Safari engines as the scanner.

**Added 2026-12-29 (acceptance):**

- The cases of the table give the same result in Chromium, WebKit and Firefox (`e2e/confirm-link.mjs` runs all three;
  the pictures are a CI artifact). Exception: the headless user agent exists only in Chromium.
- The button also comes when the script of the check never arrives: the ten seconds count from the start, not from the
  loaded script.
- On a customer's address the button without JavaScript counts only for that customer's links, like the API.
- The link that confirms a **changed address** uses the same page, so it confirms by itself too. It belongs to no
  subscription: no way (`check` or `button`) is recorded and a second opening says the link is no longer valid.
  Unchanged on purpose until the brain decides otherwise.

## 2026-12-25 – Medien: Verwendung als Logo, Symbol und Vorschaubild zählt wie jede andere (Karte 6E3E358F)

- **Entscheidung:** Liste, Seite und Löschfrage unter „Medien“ nennen neben Entwürfen und Versänden auch Logo, Symbol
  und Vorschaubild der Link-Vorschau; Löschen bleibt mit Rückfrage möglich. **Grund:** Der Server verlangte die
  Bestätigung, die Seite schickte sie nur für Entwürfe und Versände, so ließ sich das Bild nicht löschen.

## 2026-12-23 – Aus Kunden werden Newsletter: Nachforderung der Abnahme (Karte 0192E472)

- **„Gruppe ändern“ nennt vor dem Speichern, wer Zugriff bekommt oder verliert** (Konzept Bild 4), mit Rollen; wer alle
  Newsletter verwaltet, wird nicht genannt. **Grund:** das Hineinlegen ändert, wer Adressen sieht. Der Satz sagt „je nach
  Rolle auch auf die Adressen“, weil eine Rolle das Lesen von Adressen nicht enthalten muss.
- **Die Newsletter-Seite zeigt „angemeldet“ und „Zugriff: N Personen“** (Konzept Bild 2), nur für die Verwaltung aller
  Newsletter; gezählt werden Personen mit einer Rolle, direkt oder über die Gruppe.
- **Die Knöpfe je Newsletter bleiben** statt eines „Verwalten“ aus dem Konzeptbild. **Grund:** ein Sammelknopf wäre ein
  zweiter Weg mit einem Klick mehr; jede Aktion gibt es genau einmal.
- **Die Vorschau beim Verschieben nennt den gewählten Newsletter**, nicht die Liste darin, solange es je Newsletter
  nur eine gibt. Das Ziel „Newsletter“ beim Zuordnen bleibt wie auf main (ein selbst vergebener Listenname erscheint).
- **Nicht gebaut:** die Zusammenfassung „Kann Adressen sehen von …“ auf der Seite einer Person (Konzept Bild 3); die
  Angaben stehen dort bei Newsletter und Gruppe (Abnahme: optional).

## 2026-12-27 – A draft left while saving fails or hangs is kept and reported (card 484823D1)

- **Decision:** the page that is left hands its content to `left-drafts.svelte.ts`. Every other page shows a note with
  „Zurück zum Entwurf“ (at once when saving failed, after three seconds while it has no answer), and the editor takes
  the content over again. The questions on leaving (3200D68D) stay as they are.
- **Decision:** kept in memory only, for this tab. **Reason:** the text survives every page change and an expired
  session without being written to the browser's storage; closing, reloading, sign-out and newsletter switch ask.
- **Decision:** if a save was stored but its answer got lost, the editor recognises its own version and carries on;
  only a different version still shows „inzwischen geändert“. **Reason:** otherwise the person is told that somebody
  else changed the draft.
- **Not covered:** a new draft that was never created and a paused send (both are saved on a button only and ask).
- **Decision:** „Abmelden“ from the draft first finishes the running save and asks only if that takes longer than three
  seconds. **Reason:** after sign-out the save has no session, so the text typed a moment ago was lost even on a
  working server.

## 2026-12-30 – Domain cards: next step, copying all entries, unchecked values (cards 3E4351D2, E91A311F)

- **The key belongs to a sender**, so a domain without one shows „Absender anlegen“ instead of „nennt Ihr Anbieter“.
  The button shows only to who may add senders (operator). No key is made for a domain alone.
- **„Einträge kopieren“** hands over only what is still to do, as plain text.
- **Unchecked means no SPF, DMARC or MX value:** without an answer the present record is unknown, and a fresh value
  could shut out other mail servers. DKIM and CNAME do not depend on it and stay.

## 2026-12-30 – Click-through report of 1.2.0 (card 2E274AA8)

- **Decision:** the click-through also presses what a button unfolds (⋯ menus, figures on the overview, the editor of a
  new draft). **Reason:** the shorter pages of 1.2.0 hid these states from it.
- **Decision:** the rule for viewed sheets stays the one of 1.1.0 and 1.1.1 (at most 50 differing pixels against a
  reviewed run; everything else opened by reviewers, checked against their transcripts). New: every list of a reviewer
  contains one sheet with a known serious defect. **Reason:** a first quick review had missed the settings of a block
  under the sidebar; with the sheet in the list it shows whether a reviewer looks closely.
- **Decision:** four findings of the second review were fixed before the release instead of being accepted: the preview
  of a draft (a strip of 130 px on a computer), the search field on „Empfänger“ beside a filter, the footer of
  „In Bausteine umwandeln“ on a tablet, and the warning about a form without protection, which was not red in the
  simple view. **Reason:** time for one more run was left; a critical notice without red needs a decision of Lino.
- **Accepted as follow-ups, no loss of content:** „1 neue Anmeldungen“ and „30 Anmeldung noch nicht bestätigt“ (number
  and word do not match), long e-mail addresses breaking inside a word at 390 px, the sender select cutting the address,
  the placeholder „Standard“ cut in Firefox, the settings of a block over the lower part of the block menu at 390 px,
  a form listed „ohne Bot-Schutz“ that opens with the Torwache preselected, the sentence about the axis when it does start at 0,
  „Kopiert“ over the text below it for a moment. The report lists them all (R01 to R14).

## 2026-12-30 – A test mail that does not go out leaves the tested state as it was

Decision: When sending the test mail fails, the tested version, the code and the count of wrong entries go back to
what they were. The person reads "Code" and "Senden" everywhere, not "Freigabe"; the right keeps its name „Versand
freigeben“.
Reason: After a reload the draft showed "Geschickt an …" although no mail had arrived. The code of an earlier mail
that did arrive stays usable.

## 2026-12-30 – The column of block settings sticks below the editor toolbar on every page (card A387E635)

**Decision:** The column of the mail editor keeps below the toolbar through its own classes; the rule that did so only
where the editor's column scrolls by itself (`.page-scroll`) is gone.
**Reason:** On „Mails an Leser“ the window scrolls, the toolbar sticks there too and covered the top of the settings.
The browser tests check what a click at the top of the settings hits.


## 2026-12-30 – Newsletter switch stores first, like sign-out (card 6CB24D04)

**Decision:** switching the newsletter runs the same checks as „Abmelden“: a draft that saves by itself is stored first
(including words still on their way under „Text ändern“), and only if that fails or takes longer than three seconds does
one question come. The choice of the newsletter is remembered only after that.
**Reason:** acceptance f-6e4d8e54: within the pause after typing only the browser's question came, after the new choice
was already remembered; who stayed lost the draft from view and the last input, who left lost the input.

## 2026-12-26 – Draft previews exist once: the tiles replace the envelope preview (card CB582188)

- **Decision:** on „Entwürfe“ the preview of card CB582188 (tiles or list, `/admin/thumbnail/{id}`) applies. The
  envelope preview for drafts from card 13A8087A (`GET /admin/api/campaigns/{id}/preview`) is removed; this replaces
  “Draft envelopes show the saved mail” above. Sends keep their envelopes.
- **Reason:** Lino accepted the tiles (review on 26.12.), and every function exists exactly once. What the fix asked
  for stays: a draft shows its own mail, also with pasted HTML (`e2e/ui-fixes.mjs`).

## 2026-12-22 – `git pull` im Release-Stand holt den eigenen Tag (Karte CA9FF6D9)

- **Entscheidung:** Steht der Ordner auf `deploy-<Version>`, zeigt `remote.origin.fetch` auf genau diesen Tag, sonst auf
  den Branch `deploy` (`scripts/pull-deploy.sh`). `git pull` meldet dort „Already up to date“.
- **Grund:** Der Release-Commit liegt neben dem Branch. Ihn in die Linie von `deploy` zu nehmen hilft nicht: Die
  Server-Klone sind ohne Geschichte (`--depth 1`), Git kennt die Abstammung dort nicht (im Test nachgestellt).
- **Grenze:** Ein Server, der noch mit den Skripten bis 0.26.0 auf einem Release steht, meldet es bis zum nächsten
  `update.sh` weiter; das ändert kein neues Release nachträglich.

## 2026-12-23 – v0.26.1 baut auf v0.26.0 auf, nicht auf main (Karte 5F2552BF)

- **Entscheidung:** Das Patch-Release entsteht auf dem Branch `release/0.26.1` ab `v0.26.0` und enthält nur den
  DKIM-Fix und den `git pull`-Fix. **Grund:** `main` hat seit v0.26.0 die Migration `0076` (PR #277); ein Patch gegen
  eine Störung soll die Datenbank nicht umstellen.

## 2026-12-23 – Eigener Schlüssel: nie ohne Unterschrift senden, Selector per Migration 0077 (Karte 5F2552BF)

- **Entscheidung:** Im Weg „eigener Schlüssel“ ist der Selector immer `nl<id>` und bleibt bei jeder Änderung. Fehlen
  Selector oder Schlüssel, wartet die Mail mit einer Meldung, statt unsigniert rauszugehen. Bestehende Absender
  repariert die Migration `0077`.
- **Grund:** Das Ändern eines Absenders leerte den Selector, die Mails gingen ohne Unterschrift raus.
- **Zu v0.26.1:** Es enthält damit genau eine Migration (`0077`, ändert nur Daten, kein Schema). Die Nummer lässt
  `0076` von `main` frei; das spätere Update auf `main` spielt `0076` nachträglich ein.

## 2026-12-22 – Testläufe räumen hinter sich auf (Karte D8A5B081)

- **Entscheidung:** Jeder Testlauf (Testprozess) nennt seine Datenbanken `t_<Lauf>_<Zufall>` und hält, solange er
  lebt, die Datenbanksperre `newsletter_testrun_<Lauf>`. Am Ende löscht er seine Datenbanken; der nächste Lauf löscht
  nur die, deren Sperre frei ist. **Grund:** Rund 2.200 liegengebliebene Datenbanken (12 GB). Eine Sperre gibt der
  Server auch nach `kill -9` frei, Alter oder Prozessnummern müsste man raten.
- **Entscheidung:** Datenbanken alter Testläufe (`t_<16 Zeichen>`, ohne Sperre) werden erst gelöscht, wenn alle ihre
  Tabellen älter als 6 Stunden sind und niemand verbunden ist; leere bleiben. **Grund:** Ein Lauf mit altem Stand
  kann gleichzeitig laufen.
- **Entscheidung:** Tests und Skripte nennen dem Programm ihre Prozessnummer (`NEWSLETTER_EXIT_WITH_PARENT`); ist der
  Prozess weg, endet das Programm. Nur im E2E-Bau. **Grund:** Nach `kill -9` läuft kein Aufräumen im Aufrufer mehr,
  Server liefen tagelang weiter.

## 2026-12-23 – Probe der eigenen DKIM-Unterschrift unter „Absender“ (Karte F3B00450)

- **Entscheidung:** Die Seite eines Absenders mit eigenem Schlüssel schickt eine Test-Mail an die angemeldete Person
  und prüft die zurückgegebene Original-Mail (Datei oder eingefügt) gegen den bei der Domain veröffentlichten
  Schlüssel. Es wird nichts gespeichert. **Grund:** Lino 22.12.: „Jetzt umsetzen“. Das Programm liest noch kein
  Postfach; die angenommene Prüf-Mail mit Abruf per IMAP (19.12., Paket C) setzt den ungebauten Abruf voraus. Wird er
  gebaut, ersetzt er das Zurückgeben an derselben Stelle, ein zweiter Prüfweg entsteht nicht.
- **Entscheidung:** Geprüft wird mit `mail-auth` (jetzt Laufzeit-Abhängigkeit, Backend `rust-crypto`), nicht mit dem
  eigenen Signierer. **Grund:** Ein Nachbau hätte denselben Fehler wie die Unterschrift (siehe 5F2552BF).
- Die Erklärung „An einer echten Mail prüfen“ bleibt nur beim Schlüssel des Mail-Anbieters.

## 2026-12-23 – Versandbericht: Link zum Empfänger entscheidet der Server (Karte 4A197F8C)

- **Entscheidung:** Der Bericht liefert zu einer nicht zustellbaren Adresse nur dann `recipient_id`, wenn die Person
  diesen Empfänger öffnen darf (Recht `kontakte.lesen`, dieselbe Bedingung wie die Empfängerseite). Die Oberfläche
  zeigt dann einen Link, sonst Text.
- **Grund:** Nur eine Stelle prüft das Recht; ein Empfänger, der inzwischen zu einem anderen Newsletter gehört,
  bekommt so keinen Link auf „Nicht gefunden“. Die Mail „Versand abgeschlossen“ und der Assistent bleiben unverändert.

## 2026-12-23 – Tests starten das Programm nur an einer Stelle (Karte D8A5B081, Abnahme)

- **Entscheidung:** Die E2E-Tests starten das Programm ausschließlich über `program_command()`; ein Test prüft das.
  Wer selbst einen Testlauf abbricht, räumt danach sofort auf (`testdb::sweep_dead_runs`). **Grund:** Ein zweiter
  Startweg ohne Elternprozess ließ nach `kill -9` einen Server zurück, und der Abbruchtest selbst einen Rest.

## 2026-12-22 – Adresse der Anmeldeseite änderbar, frühere gelten weiter (Karte 088F4FEA)

- **Angenommen:** `docs/konzept/address-and-paths.md` (Branch `brain/address-concept-088f4fea`), laut Auftrag am 20.12. von
  Lino angenommen, gebaut nach den Empfehlungen: erster Newsletter ohne Zusatz, frühere Adressen für immer, ein Fenster
  „Bearbeiten“ (Variante A). Ersetzt „wartet auf Lino“ (19.12.) und „Der Pfad ist fest“ (21.12., Karte AB3A585F).
  Die eigene Domain je Newsletter (9BE7E000) war schon gebaut und bleibt, wie sie ist.
- **Entscheidung:** Ändern dürfen nur Personen, die alle Newsletter verwalten (wie im Konzept); wer nur
  `newsletter.bearbeiten` hat, benennt weiter nur um. **Grund:** Die Adresse ist über alle Newsletter eindeutig.
- **Entscheidung:** Der Assistent heißt `newsletter_address_set` (Konzept: `customer_slug_set`). **Grund:** „Kunden gibt es
  nicht mehr“ (22.12.).
- **Entscheidung:** Die Tabelle `former_customer_slugs` enthält nur frühere Kurznamen; der gültige steht weiter am
  Newsletter. Beim Löschen wandern sie nach `deleted_customers` und bleiben gesperrt.
- **Entscheidung:** Ein Update statt zwei. **Grund:** Die englischen Pfade (E6D09A52) sind schon in main; nach einem
  Rückweg fehlen nur Links mit einem inzwischen geänderten Kurznamen (steht im CHANGELOG).
- **Offen (23.12., Abnahme B2):** Das Konzept sah zwei Updates vor (Frage 5). Ob das eine reicht, ist als Rückfrage
  gemeldet; bis zur Antwort gilt ein Update. **Grund:** Bei zwei müsste ein Release ohne die Änderungsfunktion vorangehen.

## 2026-12-23 – Entwurf: Spam-Einschätzung steht in „Versand“ oben (Karte 6EB41730)

- **Entscheidung:** In der Spalte „Versand“ steht die Spam-Einschätzung als Erstes, darunter Empfänger, Absender und
  Textfassung. Test-Mail, Code und Freigabe bleiben unten fest. Geht die Spalte unter ihrem Rand weiter, steht in
  einer eigenen Zeile darunter „Mehr darunter“ (verdeckt nichts, ein Klick blättert weiter).
- **Grund:** Bei 1280×800 bleiben über dem Freigabe-Block rund 300 px. Unter Empfängern und Absender war die
  Einschätzung mitten im Satz abgeschnitten. Die Zahl der Empfänger steht zusätzlich im Freigabe-Knopf, sie geht beim
  Umstellen also nicht aus dem Blick. Ersetzt die Reihenfolge aus dem Eintrag zur Entwurfsansicht (Karte 75584588).
- **Breite:** Die Spalte ist 19 rem breit (vorher 17), der Erklärtext der Warnungen klein (`text-xs`), damit zwei
  Warnungen bei 1280×800 ganz passen. Auf 19 rem verliert der Editor 32 px.

## 2026-12-23 – v0.26.3: die schweren Funde aus der Fehlersuche (Karte 37740B08)

- **Entscheidung:** v0.26.3 entsteht wie v0.26.1 auf `release/0.26.3` ab `v0.26.2` und enthält nur diese acht
  Behebungen, ohne Migration. **Grund:** Auftrag; `main` hat Neues samt Migrationen.
- **Entscheidung:** Die Freigabe friert neben Absender auch die Unterschrift ein (`approved_config.signature`, der
  Schlüssel verschlüsselt wie in `senders`; der Schlüsselwechsel erfasst ihn). Früher freigegebene Versände suchen sie
  über die Absenderadresse. **Grund:** „Freigegebene Versände behalten Absender und Server“; spätere Änderungen am
  Absender dürfen weder fremd noch gar nicht unterschreiben. Keine Migration, eine ältere Version ignoriert das Feld.
- **Entscheidung:** Eine Mail darf 120 s dauern. Antwortet der Mailserver nicht, ist die Zustellung „unklar“ (nicht
  wiederholen), alles Übrige über diesen Server ruht 15 Minuten. **Grund:** Jeder neue Versuch kostet einen Empfänger
  und hält die Versandschleife für die ganze Frist auf.
- **Entscheidung:** Abgelehnte Anmeldung (530, 534, 535, 538) ist „wartet“, wie ein fehlendes Passwort.
- **Offen:** Ein beim Anhalten auf einen anderen Server umgezogener Absender: „Fortsetzen“ friert weiter den ersten
  Absender des alten Servers ein (Absenderadresse kann wechseln, Unterschrift passt dazu). Nicht Teil der acht Funde.

## 2026-12-23 – Versand zur Wunschzeit (Karte 5DF8E4E1)

- **Angenommen:** Konzept `docs/konzept/scheduled-send.md` (Branch `brain/5df8e4e1-scheduled-send-concept`, `26fa08c8`),
  von Lino am 22.12. im Review 095D0F00 angenommen; gebaut nach seinen Empfehlungen: Empfänger sind die bei der Freigabe
  (nicht spätere Anmeldungen); war der Server zur Wunschzeit aus, wird verschickt, sobald er wieder läuft.
- **Entscheidung:** Kein neuer Zustand: `approved` mit `campaigns.scheduled_at` (Migration `0079`), die Zustellungen
  tragen die Zeit als `next_attempt_at`. **Grund:** Die Versandschleife bleibt, wie sie ist, und ein Rückweg auf das
  vorige Abbild verschickt weiter zur richtigen Zeit.
- **Entscheidung:** Zeit ohne Versatz ist deutsche Zeit, in Oberfläche und Assistent. Die Oberfläche rechnet nicht
  selbst um. **Grund:** wie überall in der Verwaltung (Karte 299AC13E).
- **Entscheidung:** Ändern und Abbrechen nur vor der Wunschzeit; danach gibt es wie bisher „Anhalten“. Text oder
  Empfänger ändern geht nur über Abbrechen. **Grund:** Es geht nie ein ungeprüfter Stand raus.
- **Entscheidung:** Die Frage „Wann versenden?“ (wie im angenommenen Entwurf ein eigener Block unter dem Code)
  erscheint erst, wenn die Test-Mail verschickt ist. **Grund:** Vorher lässt sich nichts freigeben, und bei 1280×800
  blieben sonst die Hinweise der Spam-Einschätzung darüber nicht lesbar.

## 2026-12-23 – Entwurf: Hinweis auf die Spam-Einschätzung weiter oben (Karte 6EB41730, Abnahme)

- **Entscheidung:** Ist die Einschätzung in „Versand“ nach oben hinausgeschoben (nach dem Schreiben der Textfassung),
  steht über der Spalte eine eigene Zeile „Spam-Einschätzung oben: <Ergebnis>“; ein Klick blättert hin. Die Spalte
  springt nicht von selbst, weil das beim Tippen das Textfeld wegschieben würde.
- **Grund:** Sonst ließ sich freigeben, ohne die Einschätzung zur neuen Fassung im Blick gehabt zu haben.

## 2026-12-23 – CI kürzer: Teile nebeneinander, Caches nur von main (Karte BD6852E8)

- **Entscheidung:** E2E läuft in vier Jobs (`E2E_PART` in `scripts/e2e.sh`), die Betriebsskripte in einem eigenen Job
  `scripts`; `scripts/test-e2e-parts.sh` belegt, dass die Teile zusammen genau den vollen Lauf ergeben. **Grund:**
  Der Job `e2e` brauchte 25 min am Stück.
- **Entscheidung:** Der Swarm-Smoke läuft je Plattform in zwei Hälften (`SMOKE_PART`) nebeneinander auf demselben
  Runner, nicht in eigenen Jobs. **Grund:** So bleiben Bau, Smoke und Push je Plattform ein Job; das geprüfte Abbild
  muss nicht zwischen Jobs übergeben werden.
- **Entscheidung:** Rust-Caches speichert nur `main`. **Grund:** 10,7 GB belegt bei 10 GB Grenze, jeder PR und
  Probezweig legte 400 bis 800 MB an und verdrängte die Caches von `main`.
- **Stand:** arm64 lief schon nativ (`ubuntu-24.04-arm`, ohne QEMU); daran war nichts zu kürzen.

## 2026-12-23 – Rückläufer: Rückadresse, Abholen, Anzeige (Karte A4F0A6C5)

- **Entscheidung:** Der Umschlag-Absender wechselt nur dann zum Konto des Mailservers, wenn das Programm selbst
  unterschreibt, die Konto-Domain von der Absender-Domain abweicht und der veröffentlichte DKIM-Eintrag beim Senden
  zum Schlüssel passt (5 Minuten gemerkt). **Grund:** Sonst fällt DMARC (Lino 23.12., 12:10).
- **Entscheidung:** Konto = Benutzer des Rückläufer-Postfachs, sonst SMTP-Benutzer, nur wenn er eine Adresse ist.
  **Grund:** Versand-Dienste haben oft keinen Adress-Benutzer; dann bleibt alles wie bisher.
- **Entscheidung:** Kein neuer Bericht: Rückläufer stehen in „Nicht zustellbar“ des Versands, mit den vorhandenen
  Klartext-Gründen. „Nicht zustellbar“ heißt überall „sofort abgelehnt oder als Rückläufer gemeldet“.
  **Grund:** Jede Funktion nur einmal; Gründe nur an einer Stelle (Lino 23.12., 12:14).
- **Entscheidung:** Das Postfach richtet man nur in der Verwaltung ein (Passwort); `mail_servers` (Assistent) zeigt
  den Stand. **Grund:** Passwörter werden nie über den Assistenten eingegeben.
- **Offen:** POP3 als Rückfall, die Probe-Rückläufer und die Zahl „nicht zuordenbar“ aus `zustellung.md` sind nicht
  gebaut. Beim Weg „Schlüssel vom Mail-Anbieter“ bleibt die Rückadresse die Absenderadresse.
- **Grenze:** Lehnt der Postausgang das Konto als Umschlag-Absender ab (etwa ein Rückläufer-Postfach, das nicht zum
  SMTP-Benutzer gehört), zeigt das die Test-Mail; dann das Postfach des SMTP-Benutzers eintragen.

## 2026-12-22 – Bilder der Einstellungen zeigen die gemeinte Stelle (Karte 055890AC, f-9a985d4f)

- **Entscheidung:** Zustandsbilder der Einstellungen werden auf das Fenster um die gemeinte Stelle geschnitten und diese rosa
  umrandet; „ausgefüllt“ wird vor den Fehlerfällen aufgenommen. **Grund:** Abnahme f-1596aec6 (N1, N3): ganze Seiten ohne
  Markierung, und eine alte Fehlermeldung unter einer richtigen Adresse.

## 2026-12-23 – Formular-Code: Datenschutz-Link und eine Fehlermeldung (Karte 83A29B69)

- **Entscheidung:** Die Datenschutz-Adresse je Formular ist freiwillig; leer gilt die des Newsletters. Erlaubt sind
  `https://…` und ein Anker `#name`; ein Anker öffnet im selben Tab, eine ganze Adresse in einem neuen. **Grund:**
  Lino 23.12.; Seiten mit zugeklapptem Datenschutztext klappen ihn beim Klick auf genau `href="#name"` auf.
- **Entscheidung:** Eine eingetragene Adresse bleibt am Formular, auch wenn es zu einem anderen Newsletter wechselt.
  **Grund:** Sie gehört zur Website, auf der das Formular eingebaut ist.
- **Entscheidung:** Der gesendete `consent_text` bleibt unverändert, der Link steht in einer eigenen Zeile darunter.
  **Grund:** Der Einwilligungsnachweis vergleicht den Text.
- **Entscheidung:** Der Code und die eigene Anmelde- und Abmeldeseite prüfen die Felder selbst (`noValidate`);
  `required` bleibt im HTML. **Grund:** Eine Meldung an einer Stelle statt Sprechblase plus Meldung; ohne Skript prüft
  weiter der Browser.

## 2026-12-23 – Schutz vor Bots: konzeptunabhängige Teile (Karte 93BCF6BA)

- **Entscheidung:** Das Feld `turnstile` wird in Verwaltungs-API und MCP weiter angenommen, die alte Spalte läuft mit.
  **Grund:** Bestehende Aufrufe und ein Zurück auf die alte Version funktionieren.
- **Entscheidung:** Der Hauptschalter entfällt nur in der Oberfläche; `enabled` ist an, sobald ein Eingang geschützt
  ist. **Grund:** Je Eingang genügt eine Wahl.
- **Entscheidung:** Die PHP-Bibliothek ohne Formular behält den Schalter für Website-Formulare. Ein neues Formular
  bekommt die Torwache, wenn dieser an ist. **Grund:** Bisheriges Verhalten bleibt.
- **Entscheidung:** Abgelehnt wird nur eine ausdrücklich gewählte, unmögliche Kombination ohne Bestätigungs-Mail.
  **Grund:** Bestehende Formulare bleiben speicherbar.
- **Nicht gebaut (offen bis zum Konzept):** eigene IP-Sperrliste, öffentliche Listen, Verlauf je Eintrag (nur
  Tageszahlen). Die Wahl je Formular liegt vorläufig im Formular-Dialog.

## 2026-12-23 – Release erst sichtbar, wenn das Abbild da ist (Karte 14B52CFB)

- **Entscheidung:** Ein Release wird als Entwurf angelegt. `image.yml` legt nach dem Multi-Arch-Manifest den Tag
  `deploy-<Version>` an (ruft `deploy-branch.yml` auf, das nicht mehr selbst auf Release-Tags startet) und
  veröffentlicht erst danach den Entwurf. Ablauf: `docs/ci.md`, „Release“.
- **Entscheidung:** Im Kanal `stable` fragt `update.sh` vor jeder Änderung die Registry (`docker manifest inspect`).
  Nur „manifest unknown“ bzw. „no such manifest“ heißt „wird noch gebaut“; andere Fehler meldet wie bisher der Pull.
  Mit `--tag` bleibt die bisherige Meldung, denn ein vertippter Tag wird nie gebaut.
- **Nachtrag 2026-12-24:** Bei der Erstinstallation fragt `setup.sh` in den lesenden Vorprüfungen, vor `swarm init`,
  Datenbank, Secrets und `.env`. Erst `update.sh` hätte es zu spät gemerkt: „nichts geändert“ wäre falsch gewesen, und
  derselbe `setup.sh`-Befehl wäre an der schon vorhandenen `.env` gescheitert.
- **Grund:** Am 23.12. war das Release 0.27.0 ab 20:17 öffentlich, das Abbild erst ab 20:45; das Update brach mit
  „manifest unknown“ ab, nachdem die Betriebsdateien schon gewechselt waren.

## 2026-12-24 – Schutz vor Bots: Sperrliste und öffentliche Listen (Karte 91DB21BA)

- **Entscheidung:** Die eigene Sperrliste prüft das Programm beim Absenden selbst, nicht der Torwache-Kern. **Grund:**
  Der Kern kennt bewusst keine Sperrliste (KONZEPT torwache, Punkt 9); so bleibt er unverändert.
- **Entscheidung:** Öffentliche Listen nutzt der Kern (nur `raise`), geladen nur, solange ein Newsletter sie
  eingeschaltet hat, im Arbeitsspeicher. **Grund:** Keine Abrufe nach außen, die niemand wollte; nach einem Neustart
  wird neu geladen.
- **Entscheidung:** Ist der alte Turnstile-Schlüssel des Newsletters hinterlegt, heißt die Wahl „ohne Torwache“ bei der
  PHP-Bibliothek ohne Formular „Cloudflare Turnstile“. **Grund:** Genau das passiert dann; „kein Bot-Schutz“ wäre falsch.
- **Offen (nicht im angenommenen Konzept):** Debug-Ausgabe im Torwache-Widget (`data-debug`, Änderung am Kern) und die
  Zahl der erschwerten Aufgaben je Eingang (Kartenkommentar 5444766D).

## 2026-12-23: Anmeldeschutz auf aktuellem Torwache-Kern, Siegel noch aus (Karte 29214EA5)
Entscheidung: `verification` steht auf torwache `1556194`. Die Rate je Adresse erschwert nur noch, sie weist nicht
mehr ab; `Retry-After` an den Widget-Routen entfällt damit. Das neue Siegel im Absendeknopf ist im Newsletter
abgeschaltet (`seal: "off"` im ausgelieferten Skript).
Grund: Der Pilot wies vielgenutzte Adressen ab. Das Siegel ist sichtbar neu und kommt erst nach Linos Ja.

## 2026-12-24 – Schutz vor Bots: „Deutlich schwerer ab“ statt „Abweisen ab“ (Karte 91DB21BA)

Entscheidung: Die eigenen Werte heißen `raise_at` und `slow_at`; die Stufen sprechen nur noch von schwereren Aufgaben.
Grund: Der Torwache-Kern weist seit Karte 29214EA5 niemanden mehr wegen der Menge ab; „abweisen“ wäre falsch.

## 2026-12-23 – Newsletter wechseln nur in der Seitenleiste (Karte 02CD2017)

- **Entscheidung:** Der Knopf „Wechseln“ auf der Seite „Newsletter“ ist entfernt. Gewechselt wird nur über die Auswahl
  in der Seitenleiste; die Seite zeigt weiter „gerade gewählt“.
- **Grund:** Jede Funktion genau einmal (Linos Regel vom 18.12.).

## 2026-12-24 – Umlaut-Domain geht in ASCII-Form raus, gespeichert bleibt die Eingabe (Karte 0808F5D1)

- **Entscheidung:** `From`, Antwortadresse, Umschlag und `d=` der Unterschrift tragen die Domain als `xn--…`
  (`senders::ascii_domain`). In der Datenbank und auf den Seiten bleibt die Schreibweise mit Umlaut.
- **Grund:** Mit Umlaut wurde `d=` als `=?utf-8?b?…` verpackt und die Unterschrift war nie prüfbar; Server ohne
  SMTPUTF8 nehmen die Adresse nicht. Die Umwandlung beim Versand wirkt auch für schon gespeicherte Absender und
  Versände, ohne Migration.

## 2026-12-24 – Verlauf nennt eine Bestätigungs-Mail erst, wenn sie verschickt ist (Karte 56DAEE03)

- **Stand:** Den Fall der Karte (schon bestätigt, Sperrfrist) behebt seit 21.12. PR #219. Offen war der Fall, dass der
  Versand selbst scheitert: Der Verlauf nannte trotzdem „Bestätigungs-Mail verschickt“.
- **Entscheidung:** „Empfänger hinzufügen“ und „Adresse ändern“ schicken die Bestätigungs-Mail in der Verwaltung sofort
  (höchstens 30 Sekunden) statt über die Warteschlange; der Verlaufseintrag entsteht erst danach und nennt das Ergebnis.
  Die Oberfläche sagt es, wenn die Mail nicht rausging. Der Assistent (MCP) nutzt dieselbe Stelle (`web::MailRecord`).
- **Grund:** Nur so steht das Ergebnis fest, wenn der Eintrag geschrieben wird (wie beim Code zur Adresse in E-Mails).
  Die öffentliche Anmeldung bleibt bei der Warteschlange, sonst verriete die Antwortzeit, wer angemeldet ist.
- **Grenze:** „verschickt“ heißt: vom Mailserver angenommen. Eine spätere Rückläufer-Mail ändert den Eintrag nicht.

## 2026-12-24 – Zwei kürzere Seiten am Handy (Karte FF25E07D)

- **Entscheidung:** Unter 640 px steht „Anderem Newsletter zuweisen“ bei Tags und Formularen nicht mehr in der Zeile,
  sondern in „Bearbeiten“. Tablet und Rechner behalten den Knopf in der Zeile; auf jeder Größe gibt es genau einen Weg.
  **Grund:** Review BFB660F1 (Lino 23.12.) betraf die langen Handy-Seiten.
- **Entscheidung:** Der Knopf wird per CSS ausgeblendet, nicht entfernt. **Grund:** Sonst schließt das Drehen des
  Handys das offene Zuweisen-Fenster.
- **Entscheidung:** Unter 640 px sind die Rollen zugeklappt und einzeln aufklappbar; eine neu angelegte ist offen,
  eine ungespeicherte Auswahl wird auch zugeklappt angezeigt.

## 2026-12-24 – Versand zur Wunschzeit: Migration behält die Nummer 0079 (Karte 5DF8E4E1)

- **Entscheidung:** `0079_scheduled_send.sql` wird nicht umnummeriert, obwohl 0.27.0 schon `0080` und `0081`
  ausliefert. **Grund:** `sqlx` spielt beim Update jede noch fehlende Migration ein, auch eine mit kleinerer Nummer; die
  Migration ergänzt nur eine eigene Spalte und hängt an keiner der späteren.

## 2026-12-24 – Rückfrage auf jedem Weg aus ungespeicherten Eingaben (Karte 3200D68D)

- **Entscheidung:** Neben Menü, Verweisen und Tab schließen fragen auch Zurück/Vorwärts des Browsers, „Abmelden“ und
  der Newsletter-Wechsel. Alle nutzen `leave.ask`. Bleibt die Person nach „Zurück“, wird die Adresse der Seite neu in
  den Verlauf gelegt (die Vorwärts-Einträge entfallen).
- **Grund:** Abnahme f-f2772987: Über „Zurück“ und „Abmelden“ ging der Text ohne Frage verloren. Beim Wechsel des
  Newsletters wurde die neue Wahl vor der Frage gemerkt; wer blieb, hätte im falschen Newsletter angelegt.

## 2026-12-24 – Versand und Absender: Zeitpunkt je Mail, Abschluss, Zahlen, Auswahl (Karte 250EDFA8)

- **Entscheidung:** Im Durchgang zählt für jede Mail die Startzeit plus die seither vergangene Zeit (`RoundClock`):
  Sendezeit, Sperre, Wiederholung, Pausen und Grenzen. **Grund:** Ein Durchgang dauert unter Umständen Stunden.
- **Entscheidung:** Angehalten ohne offene Sendung gilt als fertig. **Grund:** Es gibt nichts fortzusetzen.
- **Entscheidung:** Gelöschte gescheiterte Empfänger bleiben als Anzahl im Bericht (`failed_deleted`), ohne Adresse.
  **Grund:** Die Zahlen gehen auf, die gelöschte Adresse kommt nicht zurück.
- **Entscheidung:** Wird der ausgewählte Absender Standard, fällt die Auswahl weg; der Newsletter folgt danach dem
  Standard. **Grund:** Wie beim Wählen: Standard wählen heißt ihm folgen. Ohne Migration.
- **Nicht neu gebaut:** „Unterschrift nach Domain-Wechsel“ (Fund 3 im Versand) ist seit 0.26.3 behoben (Commit 3da60bcf).

## 2026-12-24 – Sperrfrist spricht von Versuchen, nicht von Mails (Karte 56DAEE03, Nachbesserung)

- **Entscheidung:** Verlauf, Meldung und Assistent begründen die Sperrfrist mit „zwischen zwei Versuchen liegen
  mindestens 15 Minuten“ (höchstens 5 Versuche in 24 Stunden) und sagen „Jetzt geht keine Bestätigungs-Mail raus“
  statt „keine weitere“. Ersetzt den Wortlaut vom 13.12. (Karte C7D02F07).
- **Entscheidung:** Scheitert die Mail nach „Adresse ändern“ bei unbestätigter Adresse, nennt die Meldung die mögliche
  Wartezeit („frühestens 15 Minuten nach dem letzten Versuch“).
- **Grund:** Die Grenze zählt jeden Versuch, auch einen gescheiterten. Die alten Sätze setzten eine verschickte Mail
  voraus, die es dann nie gab. Ein neutraler Satz stimmt in beiden Fällen und braucht keinen neuen Zustand.

## 2026-12-24 – HIG-Befunde im Laborglas-Look: der Umschlag wächst mit dem Betreff (Karte 68614D67)

- **Entscheidung:** In „Entwürfe“ und „Versände“ zeigt der Umschlag den ganzen Betreff und wird bei langem Betreff höher;
  ersetzt die Kürzung nach zwei Zeilen aus der Vorlage. Der Umschlag der Übersicht bleibt, der Betreff steht dort daneben.
  **Grund:** Befund K3 der angenommenen HIG-Prüfung (FF25E07D) gilt weiter.

## 2026-12-24 – Symbol je Newsletter auf allen Leserseiten (Karte F687B460)

- **Entscheidung:** Das Symbol ist ein Bild aus „Medien“ (`mandanten.symbol_media_id`, wie das Logo), kein eigener
  Ablageort. Ausgeliefert wird es verkleinert als `/favicon.ico` (32), `/apple-touch-icon.png` (180, weißer Grund),
  `/symbol-192.png`, `/symbol-512.png` und `/site.webmanifest`, auf der eigenen Domain an der Wurzel, auf der
  Systemadresse unter `/c/<kennung>/` (an der Wurzel für den ersten Newsletter).
- **Entscheidung:** Ohne eigenes Bild: Anfangsbuchstabe auf der Akzentfarbe (angenommenes Konzept, Review 985D51EF).
  Buchstabe und Name auf dem Home-Bildschirm kommen vom Absendernamen, den Leser auf den Seiten sehen, nicht vom
  internen Namen des Newsletters (der erste heißt „Standard“); ohne Absender vom internen Namen.
  Er wird aus wenigen Strichen gezeichnet, ohne Schriftdatei und ohne neue Abhängigkeit.
- **Entscheidung:** Die Verweise im Seitenkopf setzt eine Stelle für alle HTML-Antworten außer Verwaltung und
  Assistenten-Anmeldung (`reader_symbol::head_links`). **Grund:** Keine neue Leserseite kann das Symbol vergessen.
- **Ändert** die Festlegung vom 14.12. nur darin, dass `/favicon.ico` an der Wurzel jetzt das Symbol des Newsletters
  liefert. Das Zeichen der Verwaltung bleibt unter `/admin/icon/`.
- **Stand der Oberfläche:** Die Karte „Symbol“ steht in den Einstellungen als eigener Baustein (`SymbolCard.svelte`);
  der Abschnitt „Branding“ (Karte 792E646C) war beim Bau noch nicht in `main`. Er übernimmt die Karte.

## 2026-12-24 – Vorschau beim Teilen von Links (OpenGraph, Karte 6E3E358F)

- **Entscheidung:** Titel, Beschreibung und Bild gehören zum Newsletter (`mandanten`), wie Logo und Kontaktdaten, und
  stehen in „Einstellungen“ sowie in `newsletter_settings(_save)`. **Grund:** ein Ort je Angabe, keine zweite Seite.
- **Entscheidung:** Die Angaben schreibt der Server in den Kopf der Seite; die Anmeldeseite trägt die eigenen, jede
  andere Leserseite nur Name und Logo, ohne `og:url`. **Grund:** Vorschau-Dienste führen kein JavaScript aus, und ein
  persönlicher Link darf weder Adresse noch Token weitergeben.
- **Entscheidung:** Ohne eigene Angaben Name und Logo, keine Beschreibung (Karte). Heißt der erste Newsletter noch
  „Standard“ (interner Vorgabename), steht der Absendername dort. Bilder und `og:url` nutzen die Adresse des
  Newsletters; bei Anbindung über die Website (SDK) die des Systems, weil nur dort die Seiten und Dateien liegen.

## 2026-12-24 – Einstellungen in Kategorien, eigenes Branding (Karte 792E646C)

Gebaut nach dem am 22.12. angenommenen Entwurf (Review 985D51EF).
- **Fünf Kategorien** statt der sechs der Karte: „Schutz“ ist schon die eigene Seite „Schutz vor Bots“; eine zweite
  Stelle dafür gäbe es sonst doppelt. „Zuweisen“ und „Aussehen der Verwaltung“ sieht nur, wer alle Newsletter verwaltet.
- **Website-Anbindung „Zuweisen“** steht nur unter „Zuweisen“, nicht mehr zusätzlich bei der Anbindung.
- **Überschrift, Einleitung, Knopf und Einwilligung** hat der Seiteneditor (Karte E2A85267, inzwischen auf main)
  übernommen. „Anmeldung“ verweist dorthin („Anmeldeseite bearbeiten“) und behält nur das Thema, das auf der
  Bestätigungsseite und in der Willkommens-Mail steht. Die Vorschau unter „Branding“ zeigt deshalb Vorgabetexte.
- **Symbol je Newsletter** (Karte F687B460, inzwischen auf main) steht unter „Branding“ und speichert weiter für sich,
  sofort beim Wählen; „Zurücksetzen“ nimmt es mit.
- **Vorschau beim Teilen von Links** (Karte 6E3E358F, inzwischen auf main) steht unter „Branding“ und wird mit der
  Kategorie gespeichert: Sie ist Teil des Auftritts je Newsletter. „Zurücksetzen“ lässt ihre Texte stehen.
- **Schrift** ist eine Auswahl aus drei Schriften, die ohne Nachladen überall vorhanden sind (Systemschrift bzw. Arial,
  Georgia, Verdana): Mail-Programme laden keine fremden Schriften.
- **Schwer lesbare Farbe** wird nicht abgelehnt, sondern wie bisher abgedunkelt verwendet; die Seite sagt das.
- **Kategorien haben eigene Adressen** (`/admin/settings/branding` …); die früheren Sprungmarken (`#logo`, `#contact`
  …) führen dorthin. Rechte unverändert.

## 2026-12-24 – Nachweis je Anmeldung bleibt erhalten (Karten 1F1EAA95, 069805FA, 378860DB, B707C666)

- **Entscheidung:** Der Zustimmungstext steht an der Anmeldung (`abos.consent_wording`); vor dem Überschreiben einer
  früheren Anmeldung wandert deren Nachweis nach `consent_history`. **Grund:** Am Kontakt gab es nur einen Text und eine
  Anmeldung, eine zweite oder erneute Anmeldung hat den früheren Nachweis überschrieben.
- **Entscheidung:** Eine nicht versendete Bestätigungs-Mail aus dem Formular kommt in die vorhandene Warteschlange
  (`confirmation_queue`), jetzt je Kontakt, Tag und Newsletter. **Grund:** kein zweiter Wiederholweg.

## 2026-12-24 – Rechte im Assistenten wie in der Verwaltung (Fehlersuche Rechte, F2 und F3)

- **Entscheidung:** `tag_setzen`, das nur vom Newsletter abmeldet (`reason: unwanted`, ohne `all`), braucht
  `kontakte.abmelden` statt `kontakte.aendern`; alles andere bleibt. **Grund:** dieselbe Handlung, dasselbe Recht.
- **Entscheidung:** Name, Beschreibung und Rechte einer Rolle werden in einer Transaktion gespeichert. **Grund:** Eine
  abgelehnte Änderung darf nichts halb ändern.

## 2026-12-24 – Rückweg und Update (Fehlersuche Update, Funde 2 bis 4)

- **Entscheidung:** `mandanten.default_global_mailserver_id` wird mit der Absenderwahl mitgeschrieben;
  `server_choice_seen` merkt, was diese Version geschrieben hat. Ein abweichender Wert stammt von der Vorversion nach
  einem Rückweg und gilt (Sicht `customer_senders`, Migration 0085). **Grund:** kein Trigger (braucht bei manchen
  Datenbanken besondere Rechte) und kein Startlauf.
- **Entscheidung:** Beim Start wird nur noch dem ersten Newsletter zugeordnet, wer weder Mitgliedschaft noch eigene
  Rechte hat. **Grund:** Sonst kam eine entfernte Person mit Zugang über eine Newsletter-Gruppe zurück.

## 2026-12-24 – Anmeldeseite als Seite von „Mails an Leser“ (Karte E2A85267)

- **Entscheidung:** Die Anmeldeseite ist eine Seitenart (`page_signup`) wie die anderen Leserseiten, mit dem Formular
  als eigenem Baustein, den es genau einmal gibt. Die Textfelder in den Einstellungen und am Assistenten
  (`customer_save`) entfallen. **Grund:** jede Funktion genau einmal (Lino 22.12.).
- **Entscheidung:** Der Hinweis „Die Abmeldung ist jederzeit …“ ist fest. Der Nachweis speichert den veröffentlichten
  Satz samt Hinweis; weicht der gezeigte Satz ab, wird die Seite neu geladen. **Grund:** gespeichert werden darf nur,
  was die Person gelesen hat.
- **Entscheidung:** Bei mehreren öffentlichen Listen auf einer Seite bleibt der feste Einwilligungssatz. **Grund:** ein
  eigener Satz je Liste passt nicht zu einem gemeinsamen Häkchen.
- **Entscheidung:** Migration 0090 übernimmt nur eigene Texte; die alten Spalten bleiben. **Grund:** Rückweg auf die
  Vorversion.

## 2026-12-24 – Schutz vor Bots: Zahl der schwereren Aufgaben und Konsolen-Ausgabe (Karte 77D0D146)

- **Entscheidung:** „Schwerer“ zählt das Programm selbst: eine ausgegebene Aufgabe mit mehr Bits als die Stufe des
  Eingangs (`harder` in den Tageszahlen). Die Zähler des Kerns je Ursache lassen sich nicht addieren, weil eine Aufgabe
  mehrere Ursachen haben kann. Gezählt werden Aufgaben, nicht Personen.
- **Entscheidung:** Die Zahl steht je Eingang, dort wo angenommen und abgewiesen stehen. Alle Formulare der Website mit
  Torwache teilen sich einen Eingang (ein Sitekey); je einzelnem Formular zählt nichts davon.
- **Entscheidung:** Die Konsolen-Ausgabe entsteht ohne Änderung am Kern: `src/debug_console.js` umschließt das
  ausgelieferte Widget-Skript und gibt ihm ein eigenes `fetch` und `Worker`. Ob geschrieben wird, fragt das Skript je
  Sitekey (`/protection/v1/debug`), damit auch gescheiterte Abrufe in der Konsole stehen; das Skript selbst bleibt für
  alle gleich und zwischenspeicherbar. Ohne Schalter wird nichts geschrieben. Ersetzt den offenen Punkt `data-debug`
  vom selben Tag (Karte 91DB21BA).

## 2026-12-24 – Eigene Farbe der Verwaltung im Laborglas-Look (Karte 68614D67)

- **Entscheidung:** Ohne eigene Farbe bleibt das Orange der Vorlage. Ist unter „Aussehen der Verwaltung“ eine Farbe
  gewählt, färbt sie die Hauptknöpfe; ein eigenes Logo ersetzt das Zeichen oben im Menü.
  **Grund:** Die Einstellung aus Karte 792E646C soll mit dem neuen Aussehen nicht wirkungslos werden.

## 2026-12-24 – Entfernte Personen bleiben entfernt, „+all“ in jeder Schreibweise (Karten 5B6CE6C3, 64499A35, 74B184FD, 46338C0F)

- **Befund:** Die Fehler der vier Karten waren mit den Karten 250EDFA8 und 01B89E03 behoben. Zwei Reste blieben:
  Wer die letzte Rolle über eine Gruppe verliert (auch durch Löschen der Gruppe) oder alle Newsletter verwaltet und aus
  dem einzigen entfernt wird, stand nach dem nächsten Start wieder beim ersten. Ein „+ALL“ in Großschreibung zeigte grün.
- **Entscheidung:** `users.placed` (Migration 0092) merkt, wer schon einmal Zugang hatte oder von dieser Fassung
  angelegt wurde. Nur Zeilen mit 0 (ein Abbild vor der Kundentrennung schreibt die Spalte nicht) kommen beim Start zum
  ersten Newsletter. **Grund:** Die Annahme vom 16.12. („ohne Zeile ist nur, wer aus einem Rückweg stammt“) stimmt seit
  den Gruppen nicht mehr. **Verworfen:** aus dem Protokoll schließen (wird nach der Aufbewahrungsfrist gelöscht) oder
  nur bei genau einem Newsletter nachziehen (ändert den Rückweg).

## 2026-12-24 – Sofort-Speichern am Symbol und Vorauswahl des Schutzes (Nacharbeit Karte F687B460)

- **Entscheidung:** Die Karte „Symbol“ (jetzt unter „Branding“) speichert weiter beim Wählen und sagt das selbst.
  **Grund:** Abnahme f-be3ef5f8, Befund 3: Nichts zeigte, dass sie ohne „Speichern“ speichert.
- **Entscheidung:** Die Seite „Formulare“ lädt den Stand des Bot-Schutzes zusammen mit den Formularen; erst danach gibt
  es „Neues Formular“. **Grund:** Wer sofort klickte, bekam „Kein Bot-Schutz“ statt „Torwache“ vorausgewählt (roter
  CI-Lauf 51549886386).

## 2026-12-24 – Einstellungen: Nachbesserung nach der Abnahme (Karte 792E646C)

- **Entscheidung:** Das Symbol ist ein Feld im Branding (nach den Logos) und wird mit „Speichern“ gespeichert; die
  eigene Karte mit sofortigem Speichern entfällt. **Grund:** ein Speichern je Kategorie, wie im angenommenen Entwurf.
- **Entscheidung:** Entfernen und Zurücksetzen fragen in einem Dialog mit eigenen Knöpfen nach; „Entfernen“ beim
  Aussehen der Verwaltung gilt erst mit „Speichern“. **Grund:** kein stiller Verlust.
- **Entscheidung:** Die Vorschau von Anmeldeseite und Mail kommt vom Server, mit den noch nicht gespeicherten Angaben,
  und speichert nichts. **Grund:** Sie soll zeigen, was die Leser sehen, ohne die Seite ein zweites Mal nachzubauen.
- **Entscheidung:** Die Adresse in E-Mails klappt in der Karte „Eigene Website und Adresse“ mit „Ändern“ auf.
  **Grund:** ein Speichern je Kategorie und nur ein hervorgehobener Knopf.
- Damit ist die Zeile „Die Karte ‚Symbol‘ speichert weiter beim Wählen“ (F687B460) überholt: Das Symbol speichert nicht
  mehr sofort, der Hinweis darauf entfällt.

## 2026-12-24 – Release 1.0.0 vorbereitet: eine Nummer, Entwurf bis zu Linos Ja (Karte 43D0909A)

- **Entscheidung (Lino):** Das neue Aussehen erscheint als 1.0.0, vorher kommt es in kein 0.x. Der Stand bleibt ein
  Entwurfs-PR, bis 0.29.0 veröffentlicht ist und Lino die Bilder abgenommen hat.
- **Entscheidung:** `Cargo.toml`, Oberflächen-Paket und der neueste Abschnitt der Änderungsliste tragen dieselbe Nummer;
  `tests/version.rs` prüft das. Ab 1.0.0 gehört zu jedem Release auch die neue Nummer in `Cargo.toml`.
  **Grund:** `Cargo.toml` stand bis dahin auf 0.1.0, das Programm nannte also nie seine Release-Nummer.
- **Entscheidung:** In der Änderungsliste stehen die bisher unveröffentlichten Punkte unter `[0.29.0]`, darüber
  `[1.0.0]`; beide Daten („noch nicht veröffentlicht“) werden beim jeweiligen Release eingetragen.
- **Entscheidung:** Der Release-Text liegt als `docs/releases/1.0.0.md` mit kleinen Bildern (`docs/bilder/release-1.0.0/`)
  im Repo, nicht als Release-Entwurf bei GitHub. **Grund:** So lässt er sich im PR ansehen, und es kann nichts
  versehentlich veröffentlicht werden.
- **Entscheidung:** Die Oberfläche bekommt dafür keine Anzeige der Versionsnummer. **Grund:** Sie zeigt bisher keine,
  und das Release soll nur die vorhandenen Stellen auf 1.0.0 bringen.

## 2026-12-24 – HIG-Prüfung der Laborglas-Seiten (Karte 84A94CEE)

- **Entscheidung:** Je Seite höchstens ein orangefarbener Hauptknopf; Knöpfe in Listenzeilen („Einbau und Test“,
  „DNS-Einträge“) und „Überschrift und Text“ im leeren Editor sind ruhig. **Grund:** Farbregel von Laborglas und HIG
  (eine hervorgehobene Aktion je Ansicht); ein Browsertest in `e2e/layout.mjs` hält das fest.
- **Entscheidung:** Editor-Werkzeugleiste (32 px) und Seitenmenü (40 px) bleiben unter 44 px. **Grund:** Sie haben
  eigene Karten (7A0B5C05, BDCDE5EA, BB05585F); die Prüfung nennt sie nur.
- **Entscheidung:** „Versände vergleichen“ zeigt nur die Balken mit Datum, Betreff und Zahlen, keine Tabelle mehr.
  **Grund:** Sie wiederholte jede Zahl und brach am Handy Wörter auseinander (24.12.2026, Abnahme).
- **Entscheidung:** Die Einbau-Anleitung eines Formulars hat zwei Teile: Schritte für alle, darunter zugeklappt „Für die
  Webentwicklung“ (Klassen, Schlüssel). Über MCP kommt beides als ein Text. **Grund:** Laien verstanden den Block nicht.

## 2026-12-24 – Logo und Symbol der Verwaltung aus „Medien“ (Karte 7CEE93AC)

- **Entscheidung:** „Aussehen der Verwaltung“ nutzt für Logo und Symbol denselben Baustein wie „Branding“ (auswählen
  oder im Dialog hochladen). Gespeichert wird beim „Speichern“ eine eigene, verkleinerte Kopie in `admin_branding`,
  kein Verweis auf „Medien“. **Grund:** Medien gehören zu einem Newsletter, dieses Aussehen gilt für alle; das Bild
  bleibt, wenn es dort gelöscht wird, und ist auch vor der Anmeldung abrufbar.
- **Entscheidung:** Der Server nimmt nur ein Bild aus „Medien“ des gewählten Newsletters (im Assistenten
  `logo_media_id`/`symbol_media_id` mit `newsletter`). **Grund:** dieselbe Regel wie beim Branding; die Auswahl zeigt
  auch nur diese Bilder.

## 2026-12-25 – Ladefehler in jeder Ansicht im Bild (Karte 84A94CEE, Nacharbeit)

- **Entscheidung:** `make release-images` nimmt den Ladefehler jeder Ansicht und jedes Dialogs auf, der selbst etwas lädt.
  Eine Ansicht, die dabei nicht wie beschrieben erscheint, bricht den Lauf am Ende ab. **Grund:** Abnahme f-46645ce2,
  Befund A: Die Doku nannte mehr, als die Bilder zeigten.
- **Entscheidung:** Beim Aussuchen von Logo und Symbol der Verwaltung entfällt „Beschreibung fehlt“. **Grund:** Die
  Bildbeschreibung spielt dort keine Rolle (Abnahme f-46645ce2, Befund B).

## 2026-12-25 – 1.0.0 wird veröffentlicht (Karte 43D0909A)

- **Entscheidung (Lino, Review 43DB31B4):** 1.0.0 geht hinaus, ohne Entwurfs-Hinweis, mit Datum vom 25.12. Der
  Release-Text bei GitHub ist `docs/releases/1.0.0.md`; die Bilder verlinkt er über den Tag `v1.0.0`.
  **Grund:** Relative Bildpfade zeigt eine Release-Seite nicht.
- **Entscheidung:** Spätere Arbeit an der Oberfläche (HIG-Korrekturen, PR 366; Statistik, PR 368) gehört nicht in
  1.0.0. **Grund:** Abgenommen ist der Stand ohne sie.

## 2026-12-25 – Code auf Englisch: Modul für Modul, Schnittstellen zuletzt (Karte 94EAB215)

- **Entscheidung:** Jeder Schritt übersetzt ein Modul (Dateiname, Typen, Funktionen, Kommentare, Tests) ohne
  Verhaltensänderung, je Schritt ein PR. Unverändert bleiben vorerst: Feldnamen, die Datenbankspalten oder JSON-Felder
  sind, Datenbanktabellen, Rechtenamen (`kontakte.lesen` …), Aktionsnamen im Protokoll, die Marke `// nl-frei:` und alle
  deutschen Nutzertexte. Sie folgen in eigenen Schritten, Datenbank nur per Migration mit Test gegen Altdaten,
  Schnittstellen mit den alten Namen als Alias.
- **Grund:** Alte Links, eingebaute Formulare und alte MCP-Namen dürfen nie brechen (Karte 94EAB215).
