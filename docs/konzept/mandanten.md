# Concept: tenants, mail servers and senders

As of 5.12.2026 · card „Mandanten, Mailserver und Absender in der PWA verwalten“

**Assignment (Lino, 5.12., quoted as said, in German):** „Die Mandantenverwaltung soll in der PWA einstellbar sein. Beim Setup wurde ich nach
dem Absendernamen gefragt. Das soll man alles je Mailserver einstellen können. Es soll nicht nur einen
Mailserver geben. Theoretisch soll das System viele Kunden, Mailserver, Newsletter usw. verwalten können.“

**In short:** sender and outgoing mail server move from the server configuration into the administration. There are any number of
mail servers, each with its own sender and its own sending limit; a newsletter chooses its mail server.
From now on all data belongs to a *tenant* (a customer), so that later several customers can run on one system
without tables having to be restructured. Setting up the server only asks for technical things.

## 1. Data model

```
Tenant (customer)
 ├── Mail server (1 … n, exactly one is the default)
 │     Label · Server · Port · Encryption · User · Password (encrypted)
 │     Sender name · Sender address · Reply to · Limits per minute/hour/day
 ├── Newsletters (sends) ── chooses a mail server (preset: default)
 │     └── Deliveries per contact
 ├── Contacts (recipients)
 ├── Groups with rights ── Users (membership makes someone an administrator of this tenant)
 ├── Photos, audit log
 └── (Stage 2) Website key and Turnstile, texts of the signup page, accent colour
```

| Table | New | Remark |
|---|---|---|
| `mandanten` | yes | `id`, `name`, `angelegt`, `env_uebernommen` (time of the one-time takeover, see 4) |
| `mailserver` | yes | fields as above, `mandant_id`, `standard` (at most one per tenant), `geaendert` |
| `contacts` | `mandant_id` | uniqueness of the address **per tenant** (the same address may exist at two customers) |
| `campaigns` | `mandant_id`, `mailserver_id` | mail server on creation = default; changeable while a draft |
| `user_groups` | `mandant_id` | group name unique per tenant; rights apply in the group's tenant |
| `fotos`, `audit_log` | `mandant_id` | |
| deliveries, sessions, passkeys, OAuth | – | attached to newsletter or user and inherit the tenant |

The migration creates tenant 1 (name „Standard“) and sets `mandant_id = 1`
on all existing rows. Existing data stays valid, nothing is lost.

**What the pages show:** the login page shows the sender name of the default mail server, the sidebar of the
administration the name of the active customer. Confirmation, welcome and unsubscribe mails go through the
default mail server, a newsletter and its feedback through the newsletter's mail server.

## 2. Rights

- **New right „Mailserver und Absender einrichten“** (`mailserver.verwalten`): view, create,
  change, delete mail servers, send a test mail. The group „Verwaltung“ gets it with the migration.
- Whoever writes newsletters (`versand.bearbeiten`) only sees label and sender of the mail servers, to
  choose one – no servers, users or limits.
- The password never leaves the server again: the UI only gets „password stored: yes/no“.
  Leaving it empty when editing means „unchanged“.
- **Administrators per tenant:** member of a group of this tenant. **Superadmin** (stage 2): may see, create and switch
  between all tenants; the first user from the setup becomes superadmin.

## 3. Mail servers: rules

- Several mail servers per tenant; exactly one is the default (the first one created automatically).
- **Deleting is not possible** if it is the last one, if it is the default (make another one the default first)
  or if a newsletter not yet fully sent uses it. Finished newsletters only lose the reference.
- **Test mail per mail server** to the signed-in person: immediate answer „arrived at the mail server“ or the
  reason in plain language (server not reachable, login rejected, encryption does not fit).
- **Limits per mail server** (mails per minute, hour, day): sending counts per mail server. Two newsletters
  over two mail servers do not slow each other down.
- Encryption as before: STARTTLS (default), TLS from the start of the connection (port 465) or none – without
  encryption only without user and password (test server).
- Checks on saving: valid sender address, sender name without line break, without `<`, `>` and without
  e-mail address, port 1–65535. The check also applies to the one-time takeover.

## 4. One-time takeover of the previous values

On the **first start** after the update (more precisely: as long as `env_uebernommen` is empty for tenant 1):

1. If `SMTP_FROM` and `SMTP_HOST` are in the environment, the program creates the first mail server from them:
   server, port, encryption, user, password (`SMTP_PASS` or `SMTP_PASS_FILE`, encrypted),
   sender address, sender name (`NEWSLETTER_SENDER_NAME`), limits (`NEWSLETTER_SEND_PER_*`). It becomes the default.
2. Afterwards `env_uebernommen` is set – even if there was nothing in the environment. This happens in one
   transaction with a row lock, so that two instances starting at the same time create nothing twice.

**Password in Swarm:** as long as the old secret `<STACK>_smtp_pass` exists, `update.sh` mounts it
(`stack.smtp-pass.yaml`), so that the first start takes over the password as well. Under Compose it comes from `SMTP_PASS`.

**Second start:** nothing happens, the administration applies.
**If the values differ later** (old `.env` still lying around): they are no longer read. The program writes a
notice to the log at startup (meaning: „SMTP_* is still in the environment but no longer applies – change the mail server in the
administration“). There is no second path that silently overwrites the administration.
**Fresh installation without these values:** there is no mail server at first. The overview and the page
„Mailserver“ say so clearly; signups are stored, confirmation mails only go out once a
mail server has been created (the log names the reason).

## 5. Key for encrypting the passwords

- **Where from:** `NEWSLETTER_ENCRYPTION_KEY` (32 bytes, Base64), in Swarm always as secret `<STACK>_encryption_key`
  (`NEWSLETTER_ENCRYPTION_KEY_FILE`). `setup.sh` generates it itself (`openssl rand -base64 32`); nobody has to
  type it. Whoever wants to keep it outside the Swarm (move, restore) generates it beforehand and
  passes it with `--encryption-key-file`; the file then belongs in the backup *separate* from the
  database. On an update from the old state `update.sh` creates the missing secret once; it never replaces an
  existing one.
- **Method:** AES-256-GCM, a new random number (nonce) per password. Stored is
  `v1:<key identifier>:<nonce>:<ciphertext>`; the identifier is the first 8 characters of the SHA-256 of the
  key. This way the program recognises a wrong key instead of decrypting nonsense.
- **If the key is missing** or is not a 32-byte value: the program does not start and says what is missing.
- **Wrong key** (identifier does not match): the program starts, the mail server shows „Passwort lässt sich
  nicht lesen – bitte neu eingeben“, mails through it fail with this reason.
- **Change (rotation, stage 2):** new key in `NEWSLETTER_ENCRYPTION_KEY`, the old one additionally in
  `NEWSLETTER_ENCRYPTION_KEY_OLD`; at startup all passwords are encrypted with the new one, then the
  old one can go. The format with identifier is already there for this in stage 1.

## 6. Setting up the server (setup.sh, settings.sh)

`setup.sh` now only asks: stack name, public address, port, database (server, name, user, password,
TLS), website connection (as before, optional) and the first administrator (address, name). It generates the
encryption key itself as a secret. **No more questions** about sender name, sender address, server,
port, encryption, user or password of the outgoing server. The secret `<STACK>_smtp_pass` is dropped for new installations.
In `.env.example` and the table of `settings.sh` the old outgoing server values remain only empty in the group
„Übernahme vom alten Stand“: an old `.env` thus stays valid and provides the takeover on the first start;
for a new installation they stay empty. After the first login the administrator creates the outgoing server under
„Mailserver“ and sends a test mail.

## 7. Administration pages (stage 1)

New entry **„Mailserver“** in the administration area (only with the new right).

**List** (390 px: cards below each other; desktop: two columns)

```
Mailserver                                              [ + Mailserver anlegen ]
Über diese Mailserver gehen Newsletter und Bestätigungs-Mails hinaus.

┌──────────────────────────────────────────────┐
│ Hauptpostfach                    ★ Standard  │
│ Absender: Beispielpraxis <news@example.test> │
│ Server: smtp.example.test, Port 587 (STARTTLS)│
│ Höchstens 10/Minute · 60/Stunde · 500/Tag    │
│ [Test-Mail an mich]  [Bearbeiten]  [Löschen] │
│ ✓ Test-Mail ist beim Mailserver angekommen.  │
└──────────────────────────────────────────────┘
```

Empty: „Noch kein Mailserver eingerichtet. Ohne Mailserver gehen keine Bestätigungs-Mails und keine Newsletter
hinaus.“ with the button „Ersten Mailserver anlegen“.

**Edit / create**

```
Absender                              Postausgang
  Bezeichnung   [Hauptpostfach      ]   Server        [smtp.example.test]
  Absendername  [Beispielpraxis     ]   Port          [587]
  Absenderadr.  [news@example.test  ]   Verschlüssel. [STARTTLS (üblich, Port 587) ▾]
  Antwort an    [                   ]   Benutzer      [news@example.test]
                                        Passwort      [•••• gespeichert – leer lassen behält es]
Versandgrenzen   je Minute [10]  je Stunde [60]  je Tag [500]   (0 = keine Grenze)
[✓] Standard für Bestätigungs-Mails und neue Newsletter
                                                   [Abbrechen]  [Speichern]
```

**Test mail:** result directly on the card – green „Test-Mail an a@example.test ist beim Mailserver
angekommen. Bitte im Postfach nachsehen.“ or red with a reason, e.g. „Der Mailserver hat die Anmeldung
abgelehnt. Bitte Benutzer und Passwort prüfen.“

**Without the right:** notice page „Nicht freigegeben“ as on the other pages.

**Newsletter:** in the draft a selection „Versenden über“ with the mail servers (preset: default); in the
view of an approved newsletter the chosen sender is shown. The page **Einstellungen** no longer shows
sender and limits, but refers to „Mailserver“.

## 8. Stages

**Stage 1 (now, on its own branch, merge after the first send):**
tables `mandanten` and `mailserver`, `mandant_id` everywhere (section 1), mail server page with create,
edit, delete, default and test mail, encrypted password, new right, choice per newsletter,
limits per mail server, one-time takeover from the environment, `setup.sh`/`settings.sh` only technical things.
Tested with E2E tests against MariaDB and Mailpit (Rust and browser).

**Stage 2 (own card):** create and rename tenants in the administration, invite administrators per tenant,
switcher at the top for superadmins, website key and Turnstile per tenant (instead of secrets), texts of the
signup page and accent colour per tenant, assistant (MCP) tenant-capable, key change (section 5),
signup page per tenant (own address or path).

As of 7.12.: stage 2 is implemented. Signup page per tenant as path `/k/<kennung>/`; details and the
protection rules between the customers are in `docs/entscheidungen.md` (7.12.).

**Not part of this:** receiving bounces via IMAP, own mail server software.

## 9. What changes for operations

| Before | New |
|---|---|
| `NEWSLETTER_SENDER_NAME`, `SMTP_HOST`, `SMTP_PORT`, `SMTP_TLS`, `SMTP_USER`, `SMTP_FROM`, `NEWSLETTER_SEND_PER_*` in `.env` | only as a one-time source for the takeover (group „Übernahme vom alten Stand“, empty for new installations); `setup.sh` no longer asks for them |
| Secret `<STACK>_smtp_pass` | dropped for new installations; on an update from the old state it stays mounted for the takeover and is deleted after the first send |
| – | Secret `<STACK>_encryption_key`, mandatory; `setup.sh` creates it, on an update from the old state `update.sh` |
| Rollback with `update.sh --rollback` | works with the new deploy checkout; keep `<STACK>_smtp_pass` and `SMTP_*` until after the first send |
| Change outgoing server via `settings.sh` + redeploy | in the administration, takes effect immediately |
