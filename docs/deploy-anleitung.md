# Deploy guide

For the first setup on the server. First everything runs against the test mail server Mailpit (no
mail goes out), then you switch to the real outgoing mail server. Background is in the
[manual](https://github.com/MagicalWig34653/newsletter-rs/blob/main/docs/HANDBUCH.md#operations), open decisions in the
[concept, section 6](https://github.com/MagicalWig34653/newsletter-rs/blob/main/docs/konzept/technisches-konzept.md).

There are two ways, both read the same environment file `.env` in the project folder (permissions `600`):

- **Swarm** (standard way like Todolino and Timetrack): stack `deploy/swarm/stack.yaml`, updates only via
  `deploy/swarm/update.sh`, secrets as Swarm secrets, external MariaDB. See [section Swarm](#swarm).
- **Docker Compose on one host** without Swarm, with its own MariaDB and Mailpit: steps 1 to 10 below.

Steps 5 to 8 (click through, assistant, real outgoing mail server, import) apply to both ways; in the Swarm, instead
of `C exec -T app …` run the command in the running replica (`docker exec $(docker ps -q -f name=newsletter_app) …`).

For Compose: if the existing reverse proxy itself runs as a container, it cannot reach
`127.0.0.1` of the host: then attach `app` additionally to the proxy's network in an override file of your own
and enter the network in the administration under “Server” at “Zusätzliche Proxys” if it is not a private network
(private networks count automatically; only enter it if nobody untrusted is in it besides the proxy).
Only **one instance** of `app` may ever run.

## From zero to the first send

One page in the order in which things happen one after another (Swarm; Compose: `deploy/compose/…`).

1. **DNS:** the name of the public address points to the server.
2. **Files:** `git clone --depth 1 --single-branch -b deploy https://github.com/MagicalWig34653/newsletter-rs.git /srv/newsletter && cd /srv/newsletter`
3. **Set up:** `sudo deploy/swarm/setup.sh` asks for address, database and the first person with access. If database
   and user do not exist yet: choose “Anlegen” in the message about the check (or `--db-admin-user root --db-admin-password-file DATEI`).
4. **Proxy:** take over `proxy-nginx.conf` from the project folder or enter the named Zoraxy fields, then get the
   certificate. For large imports, set the “Response Timeout” in Zoraxy for the target under “Advanced Options” to
   600 seconds. [Zoraxy setting](https://github.com/tobychui/zoraxy/blob/main/src/web/snippet/upstreams.html#L122-L142)
5. **Block the port:** answer the prompt with yes (or `sudo deploy/swarm/firewall.sh block`).
6. **Save the key elsewhere:** copy `schluessel-sichern.txt` into the password store, then delete the file.
7. **Check:** `sudo deploy/swarm/healthcheck.sh --setup` shows what is still open.
8. **Sign in:** open the setup link (valid 60 minutes; new one: `deploy/swarm/admin.sh anlegen …`), create a passkey,
   a second one under “Konto”.
9. **Mail server:** create it in the administration, set up SPF, DKIM and DMARC following the mail provider's
   instructions and send “Test-Mail an mich”. In the headers of the mail, `dkim=pass` shows the result of the
   signature check.
10. **Settings:** enter the test address for test mails and the recipients of the send report; switch on the assistant
    under “Server”.
11. **Trial run** (step 5 below), then import contacts and send the first campaign as a test to the test address.

The “Übersicht” of the administration shows under “Noch offen” what of this is missing.

## Quick path: three commands

Compose (all in one) or Swarm (external MariaDB) – both with a terminal interface, without a terminal with options:

```sh
git clone --depth 1 --single-branch -b deploy https://github.com/MagicalWig34653/newsletter-rs.git /srv/newsletter && cd /srv/newsletter
deploy/compose/setup.sh        # or deploy/swarm/setup.sh: two or three questions
deploy/compose/healthcheck.sh  # state and version
```

In the dialog (whiptail) an overview follows before anything is created: every entry can be changed there, “Abbrechen”
creates nothing. Without whiptail or dialog the script asks line by line.

Then open the link for the passkey in the browser and create the outgoing mail server with sender under *Mailserver*.
The questions and their reasons: [deploy-fragen.md](https://github.com/MagicalWig34653/newsletter-rs/blob/main/docs/deploy-fragen.md). Further scripts:
`update.sh` (what is new, one confirmation), `settings.sh`, `admin.sh`, Compose only: `backup.sh`, `restore.sh`;
TLS proxy example `deploy/proxy/nginx.conf.example`. The detailed steps are below.

## Clarify beforehand

| What | What for |
|---|---|
| Public address with DNS record and TLS certificate | is in every confirmation and unsubscribe link; do not change it after the first send |
| Outgoing mail server: host, port, access, volume limits, TLS type | sending; plus SPF and DKIM for the sender domain. Entered in the administration under “Mailserver”, not in `.env` |
| Sender address and sender name | header of every mail; per mail server in the administration |
| Address for test mails and for the report | assistant and report after sending |
| Reverse proxy on the server | TLS and the real reader IP |

## 1. Bring the operating files onto the server

The image comes ready-made from `ghcr.io/magicalwig34653/newsletter-rs` (linux/amd64 and linux/arm64). Only the
operating files from the branch `deploy` go onto the server:

```sh
git clone --depth 1 --single-branch -b deploy https://github.com/MagicalWig34653/newsletter-rs.git /srv/newsletter
cd /srv/newsletter
```

## 2. Create the environment file

```sh
cp .env.example .env && chmod 600 .env
openssl rand -hex 24                             # once each for the two database passwords
openssl rand -base64 32                          # NEWSLETTER_ENCRYPTION_KEY (secrets in the database)
C() { docker compose --env-file .env -f deploy/compose/compose.yaml "$@"; }
```

`.env` stays on the server (it is in `.gitignore`). To be entered:

| Variable | Required | Meaning |
|---|---|---|
| `NEWSLETTER_IMAGE_TAG` | yes | Fixed tag of the image (`sha-<short>` or `1.2.3`, never `latest`) |
| `NEWSLETTER_PLATFORM` | yes | Platform of the server (`linux/amd64` or `linux/arm64`) |
| `NEWSLETTER_PORT` | | Port on `127.0.0.1` for the proxy |
| `MAILPIT_UI_PORT`, `COMPOSE_PROJECT_NAME` | | change only if needed: port of the Mailpit interface, name of the stack (also determines the network name) |
| `MARIADB_DATABASE`, `MARIADB_USER` | | Database and user |
| `MARIADB_PASSWORD`, `MARIADB_ROOT_PASSWORD` | yes | letters and digits only |
| `NEWSLETTER_PUBLIC_URL` | yes | public address with `https://`; only requests from this origin are accepted |
| `NEWSLETTER_ENCRYPTION_KEY` | yes | Key for the secrets in the database; put it next to the backup (without it they have to be entered or generated again, the second sign-in step too) |
| `NEWSLETTER_MCP_IMPORT_DIR` | | Import folder in the container; empty = import via the assistant is off |
| `NEWSLETTER_PASSKEY_RP_ID` / `NEWSLETTER_PASSKEY_ORIGIN` | | Only needed if the administration does not run under `NEWSLETTER_PUBLIC_URL`. Passkeys need `https://` and a name (no IP address) |

## 3. Start and check (trial run with Mailpit)

```sh
C up -d
C ps                                             # app, db, mailpit: healthy
C logs app                                       # no errors
curl -i http://127.0.0.1:<NEWSLETTER_PORT>/ready     # 200
```

At startup the program creates its tables itself. Outgoing mail server, sender, addresses and texts are not in `.env`
but in the administration (steps 5 and 7). For the trial run, create there under “Mailserver” a server `mailpit`, port
`1025`, encryption “Keine”, without a user, enter a sender address under `example.test` and before that switch on
“Mailserver mit privater Adresse erlauben” under “Server” (Mailpit is in the Compose network). The interface
of Mailpit is only reachable locally: from your own computer `ssh -L 8025:127.0.0.1:8025 <server>`, then
`http://127.0.0.1:8025`.

## 4. Reverse proxy

The proxy forwards the public address to `127.0.0.1:<NEWSLETTER_PORT>` and sets `X-Forwarded-For`
(Caddy by itself; nginx: `proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;`). If the proxy comes from a
private network (the usual case), nothing needs to be entered. Otherwise enter in the administration under “Server” at
“Zusätzliche Proxys” the address it arrives from, usually the gateway (takes effect without a restart):

```sh
docker network inspect newsletter_default --format '{{(index .IPAM.Config 0).Gateway}}'
```

## 5. Click through

With an invented address (`test1@example.test`), as long as Mailpit is set.

1. Open the public address `/subscribe`, on the computer and on the phone: name and colour are right, padlock in the
   browser.
2. Sign up with the checkbox: the page says thank you; Mailpit holds “Bitte bestätigen Sie …”, the link points to the
   public address.
3. Confirm: page “bestätigt”, the welcome mail in Mailpit.
4. Check the reader IP, it must be your own public IP, not that of the proxy:
   ```sh
   C exec -T db sh -c 'exec mariadb -u"$MARIADB_USER" -p"$MARIADB_PASSWORD" "$MARIADB_DATABASE" -e "SELECT signup_ip FROM contacts ORDER BY id DESC LIMIT 1"'
   ```
5. Unsubscribe link from the welcome mail: unsubscribe, the page confirms it. Then sign up again with the same address
   and confirm (at the earliest 15 minutes after the last mail to this address) or use a second
   test address, so that there is a recipient.
6. Connect the assistant (step 6), then in the chat: create a draft → test mail (in Mailpit: box with
   number of recipients and approval code) → “an alle senden, Code …” (send to all, code …) → report. Mailpit holds
   the newsletter and the report “Versand abgeschlossen”.

## 6. Connect the assistant

The assistant reaches the newsletter publicly over HTTPS at `<public address>/mcp`, protected with
OAuth (same design as thermoctl). Each person signs in with their own user; only what their user group may do is
permitted (`assistent.lesen`, `assistent.versenden`; the group “Verwaltung” has both).
Sending still only happens with the approval code from the test mail. The reverse proxy needs no rule
of its own: `/mcp`, `/oauth/…` and `/.well-known/…` go to the program like all other paths.

1. In the administration under “Server” switch on the assistant access (needs `https://`; takes effect without a
   restart, the page shows the address `https://…/mcp`).
2. Create a user, if not done yet (see [Administration and passkeys](#administration-and-passkeys)):
   ```sh
   C exec -T app /usr/local/bin/newsletter benutzer anlegen --email <address> --name "<name>"
   ```
3. Quick check from your own computer:
   ```sh
   curl -i -X POST https://<public address>/mcp -H 'content-type: application/json' \
     -d '{"jsonrpc":"2.0","id":1,"method":"ping"}'
   # expected: 401, header WWW-Authenticate: Bearer resource_metadata="https://…/.well-known/oauth-protected-resource/mcp"
   curl -s https://<public address>/.well-known/oauth-protected-resource/mcp     # resource, authorization_servers
   curl -s https://<public address>/.well-known/oauth-authorization-server       # issuer, authorize, token, register
   ```
4. Enter the connector:
   - **Claude (claude.ai, desktop, phone):** Settings → Connectors → add a custom connector, URL
     `https://<public address>/mcp`, without client ID and secret. On connecting, the newsletter's page
     “Assistent verbinden” opens.
   - **Claude Code:** `claude mcp add --transport http newsletter https://<public address>/mcp`, then
     run `/mcp` and sign in to `newsletter`.
   - **Todolino:** enter a connector with the same URL; the sign-in works the same way.
5. OAuth sign-in: on the page “Assistent verbinden” choose “Mit Passkey anmelden und verbinden” and confirm the
   passkey, or sign in with e-mail address and password (plus code). Afterwards the
   client shows the tools (draft, test mail, approval, pause/resume, report, list, import).

A sign-in is valid for 30 days from last use (access token 1 hour, renewed automatically).
Whoever is locked or loses the right no longer gets in with the next call. The client revokes individual
sign-ins via `/oauth/revoke`; a reused refresh token blocks the
sign-in by itself.

`newsletter mcp` (stdio) still exists, but only for local tests; a connection via SSH is not
intended.

### Administration and passkeys

Administration (`<public address>/admin`) and assistant sign-in work with a passkey or with
e-mail address and password (see the manual, `docs/HANDBUCH.md`, “Sign-in: password or passkey”). Passkeys need `https://` and a name; with an
IP address or `http://` (except `localhost`) the program reports “Passkeys sind aus” at startup, and nobody can sign in.

1. Create the first administrator. The program prints a link, valid for 60 minutes and only once:
   ```sh
   C exec -T app /usr/local/bin/newsletter benutzer anlegen --email <address> --name "<name>"
   ```
2. Open the link on the device the person will sign in with from now on, enter a device name and
   choose “Passkey einrichten”. Afterwards they are signed in.
3. Under “Konto” create a second passkey right away (e.g. phone or security key). The last
   passkey cannot be removed.
4. Further people are created under “Personen & Rechte”, with an invitation by e-mail or with a link to
   pass on; the link is valid for 48 hours. If someone has no device with a passkey any more, an administrator sends
   a new link (48 hours) on the person's page with “Zugang zurücksetzen”,
   or the person requests it themselves on the sign-in page under “Kein Passkey zur Hand?” (60 minutes).
5. If you lock yourself out completely (no administrator has a passkey any more), step 1 with the same address
   creates a new link.

## 7. Switch to the real outgoing mail server

1. Discard the trial data while there are no real contacts yet. **Deletes the whole database:**
   `C down -v`
2. Start only program and database (without Mailpit): `C up -d app db`.
3. In the administration under “Mailserver” create the real outgoing mail server (server, port, encryption STARTTLS
   or TLS with port 465, user, password, sender name and address, limits), mark it as default and
   send “Test-Mail an mich”. Then delete the mail server “mailpit”.
4. Sign up with your own address, confirm, unsubscribe. Check: the mail arrives, not in spam, SPF and DKIM “pass” in
   the headers.
5. One test mail via the assistant to the test address. Only then import.

## 8. Import contacts from Mailchimp

The import sends no mails. First the trial run (saves nothing), compare numbers, then execute.
Take a backup first (step 9, with Swarm [Backup](#backup)). The running state must contain the
ZIP import: image `sha-<short>` from the merge of this function onwards (step 10, with Swarm
[Update](#update)).

### Export in Mailchimp

1. **Note the numbers:** under *Audience → All contacts* filter by e-mail status and write down how
   many *Subscribed*, *Unsubscribed* and *Cleaned* there are. The trial run is compared with these.
2. Open *Audience* (with several audiences choose the right one at the top) → **Export audience** → in the window
   “Export all contacts?” **Export CSV**.
3. Mailchimp notifies by mail when the export is ready. Download under *Audience → More options →
   Export history* → **Download** (available for 30 days).

The result is a ZIP with one CSV file per status (`subscribed_…`, `unsubscribed_…`, `cleaned_…`,
possibly `nonsubscribed_…`). **Do not unpack it, do not open it in Excel** (Excel changes separators and
character set). Never put the ZIP in the repo. Mailchimp exports archived contacts separately; they are not
needed. Source: [Mailchimp help “View or export contacts”](https://mailchimp.com/help/view-export-contacts/).

### Way A: upload in the administration (recommended, also with Swarm)

No file goes onto the server.

*Verwaltung → Import* → at **ZIP-Datei aus Mailchimp** choose the ZIP → time zone `Europe/Berlin` →
**Probelauf** → compare numbers → **Import ausführen**.

### Way B: on the server (Docker Compose only)

Copy the file from your own computer to `/srv/newsletter-import/mailchimp.zip`. The folder deliberately lies next to
`/srv/newsletter`: the branch `deploy` is checked out there and stays unchanged.

```sh
ssh <server> 'mkdir -p /srv/newsletter-import && chmod 755 /srv/newsletter-import'
scp ~/Downloads/<export>.zip <server>:/srv/newsletter-import/mailchimp.zip
ssh <server> 'chmod 644 /srv/newsletter-import/mailchimp.zip'   # the user in the container must be able to read it
```

Then on the server, in `/srv/newsletter` and with `C` from step 2:

```sh
C run --rm --no-deps -v /srv/newsletter-import:/import:ro app import mailchimp \
  --zip /import/mailchimp.zip --zeitzone Europe/Berlin     # trial run; to save: append --ausfuehren
```

### Trial run: these numbers are expected

After the trial run the administration shows everything without expanding; the subcommand (way B) names the same
numbers in the lines of its report.

| In the administration | In the report of the subcommand | Expected |
|---|---|---|
| “Probelauf: Es wurde nichts gespeichert.” | “Trockenlauf – nichts gespeichert” | |
| *Je Status*, column **In den Dateien**: Angemeldet / Abgemeldet / Bereinigt | Gelesene Zeilen | the numbers *Subscribed* / *Unsubscribed* / *Cleaned* noted in Mailchimp |
| *Je Status*, column **Neu** | Neu angelegt, below it per status | like “In den Dateien”, minus duplicates, skipped ones and addresses already in the database (your own test address from step 7). Unsubscribed and cleaned ones are in their own rows, not with the subscribed |
| *Je Status*, column **Geändert** | Geändert | 0, at most your own test addresses |
| Nicht übernommen | Nicht übernommen (files in the ZIP) | only `nonsubscribed_…` (never subscribed) and SMS data; if the section is missing, that is fine too |
| Übersprungene Zeilen | Übersprungene Zeilen | none; otherwise look at every row |
| Angemeldet ohne Bestätigungszeit | Angemeldet ohne Bestätigungszeit | signups without a confirmation time as proof; if there are many, clarify before executing |

If a number does not fit, do not execute. If the trial run aborts with a message (missing column,
unknown file in the ZIP), nothing is saved; the message names the file.

After the real run, another trial run: Neu 0 and Geändert 0 (way B: the same command without `--ausfuehren`).
Then delete the ZIP on your own computer, with way B also on the server
(`rm /srv/newsletter-import/mailchimp.zip`).

**Time zone:** the times in the export carry no time zone, and Mailchimp does not document it; according to
third-party reports it is the one set in the Mailchimp account. If something other than Berlin is set there, specify
it. A wrong choice only shifts the stored proof times by the hour difference.

### Checklist Mon 7 Dec

- [ ] Server runs with an image that contains the ZIP import
- [ ] Subscribed / Unsubscribed / Cleaned noted in Mailchimp
- [ ] Audience exported, ZIP downloaded, not unpacked
- [ ] Backup taken
- [ ] Trial run: numbers match the note, 0 skipped rows
- [ ] Import executed, second trial run shows 0 new and 0 changed
- [ ] ZIP deleted on the computer (with way B also on the server)
- [ ] Change nothing in Mailchimp until the send, otherwise export again and import once more

## 9. Backup

```sh
deploy/compose/backup.sh          # to backups/newsletter-<time>/ (dump, row counts, checksums), the last 14
```

`deploy/compose/update.sh` backs up by itself before every update. Nothing runs by itself for the time in between: from
the real import on, schedule it daily (e.g. via cron). The backup contains personal data: keep it encrypted and
outside the server. The key `NEWSLETTER_ENCRYPTION_KEY` is not in it.

## 10. Later update

First back up (step 9), then:

```sh
deploy/compose/update.sh --dry-run                # what would change, with preflight check
deploy/compose/update.sh                          # fetches the operating files, checks, asks once, backs up, rolls out
```

**Preflight check:** if a version needs the existing data in a certain state before the switch, `update.sh` checks this
itself with the new image before it switches anything. Nothing has to be run by hand. If the check does not pass, the
running system stays unchanged, the previous version keeps running, and the message names the reason and the next
step. `--dry-run` checks in the same way (it loads the new image for that) and changes nothing.

On the operating files and the git folder: [Operating files and git folder](#operating-files-and-git-folder).

**Which states can be updated:** update only from v0.12.0; older installations first to v0.16.0 (the takeover of old
`.env` values runs there: `SMTP_*`, sender, limits, addresses, texts, colour, website key). From v0.12.0 these values
are in the database and are maintained in the administration; the program no longer reads lines for them in the `.env`.
They do no harm; tidy up with `deploy/compose/settings.sh` (menu item “Alte Zeilen aufräumen”) or `--cleanup`,
`update.sh` offers this once. `deploy/compose/update.sh` creates a missing key for the secrets in the database in `.env`
itself; by hand (only needed if it is missing):

```sh
echo "NEWSLETTER_ENCRYPTION_KEY=$(openssl rand -base64 32)" >> .env
```

The key is part of the backup and is never changed.

## Changing the key

With `NEWSLETTER_ENCRYPTION_KEY` the mail server passwords, Claude, website and DKIM keys, the
Turnstile Secret Keys and the secrets of the second sign-in step (authenticator app) are stored encrypted in the database. Changing works by giving the program both keys once: at startup
it re-encrypts everything with the new one and reports the number in the log. Back up the database first.

```sh
deploy/swarm/settings.sh --rotate NEWSLETTER_ENCRYPTION_KEY    # Compose: deploy/compose/settings.sh
deploy/swarm/update.sh --redeploy                              # Compose: deploy/compose/update.sh
```

The previous key stays entered until rollout; the app re-encrypts everything at startup and reports the
number in the log, after which `update.sh` empties the entry. Save the new key from `schluessel-sichern.txt`. If a
secret can be read neither with the old nor with the new key, startup aborts and changes nothing.


## Rollback

### Rollback with several customers

An image from before tenants stage 2 does not separate customers: there a campaign would go to the recipients of all
customers. `update.sh --rollback` (Compose and Swarm) checks this and aborts, with a reason, a rollback to such an
image as soon as the database has more than one customer, or if the number cannot be determined. Nothing has been
changed then.

- The check looks at the program in the target image to see whether it separates customers; rollbacks between images
  with customer separation run as before.
- The number of customers comes from `newsletter migrate` with the running image (in the Swarm the job
  `<STACK>_migrate`). This brings the database to its schema, which is normally already the case.
- Instead: go with `update.sh --tag` to a corrected image, or with `--rollback --tag` to an earlier one that already
  separates customers. As a last resort restore the backup from before the second customer (everything since then is
  gone).
- The block only works through `update.sh`. So do not set the tag back by hand in `.env`.

Users that an old image creates after a rollback get membership of the first (then only) customer on the next
update.

**First setup goes wrong:** `C stop` (data is kept) and remove the entry in the proxy. The
previous procedure keeps running unchanged.

**Switching off the assistant access:** switch it off in the administration under “Server”. `/mcp`, `/oauth/…` and the metadata then respond with 404, existing sign-ins are no
longer valid. The OAuth tables remain and do not disturb older images (for database changes see below).

**Running send with an error:** “anhalten” (pause) in the chat, or
`C exec -T app /usr/local/bin/newsletter campaign pause <number>`. Mails already sent stay sent.

**Update goes wrong, back to the previous image (Compose, data stays):** `deploy/compose/update.sh --rollback`.
The script sets the old tag and `NEWSLETTER_MIGRATE_ON_START=aus` in `.env` (otherwise the older image does not start
against the newer database), the next update switches the migrations back on. With several customers see
[Rollback with several customers](#rollback-with-several-customers). What else applies is under
[Rollback to an older state](#rollback-to-an-older-state).

**Data broken:** restore the backup (created before every update, step 9):

```sh
deploy/compose/restore.sh backups/newsletter-<time>   # asks first, stops the app, replaces the database
# set NEWSLETTER_IMAGE_TAG in .env to the previous tag, then:
C up -d app
```

Signups and unsubscribes since the backup are lost in the process; enter unsubscribes from this period by hand
before the next send.

## Swarm

Standard way as with Todolino and Timetrack (rule set for server projects). The program is stateless: data only in
the external MariaDB, secrets as Swarm secrets, migrations as a one-off job before rollout. Values and
secrets at a glance: [BETRIEB.md](BETRIEB.md).

### Beforehand

- Swarm manager with access to `ghcr.io` (`docker login ghcr.io` as long as the package is private).
- **No existing Docker network needed.** Like Todolino (port 38080): the stack brings its own network `intern`
  and publishes the app via the routing mesh on the host port `NEWSLETTER_SWARM_PORT` (default `38090`,
  `setup.sh --port`). The server's TLS proxy (TLS 1.3) forwards the public address to
  `http://127.0.0.1:38090` and sets `X-Forwarded-For` (nginx: `proxy_set_header X-Forwarded-For $remote_addr;`).
- **Reader IP:** via the routing mesh the proxy arrives at the program from the network `ingress` (usually
  `10.0.0.0/24`, `docker network inspect ingress --format '{{(index .IPAM.Config 0).Subnet}}'`). As a private network
  it counts automatically; only a public network is entered in the administration under “Server” at
  “Zusätzliche Proxys”.
- **Block the port from outside:** Swarm publishes on all interfaces, and Docker bypasses `ufw`. Otherwise
  someone can call the port directly and fake someone else's reader IP. Rule in the chain `DOCKER-USER`, e.g.
  `sudo deploy/swarm/firewall.sh block` (IPv4 and IPv6, with systemd also after a restart; `check`, `remove`;
  `setup.sh` asks about it, without a terminal `--firewall`). With several nodes, run it on each.
- External MariaDB. `setup.sh` creates database and user itself on request (enter the administrator access once, it
  is not stored). By hand:
  `CREATE DATABASE newsletter; CREATE USER 'newsletter'@'%' IDENTIFIED BY '<password>'; GRANT ALL ON newsletter.* TO 'newsletter'@'%';`
- The points from “Clarify beforehand” above (address, outgoing mail server, sender, test addresses).

### First installation

```sh
git clone --depth 1 --single-branch -b deploy https://github.com/MagicalWig34653/newsletter-rs.git /srv/newsletter
cd /srv/newsletter
deploy/swarm/setup.sh --dry-run   # shows which details, secrets and services would be set up
deploy/swarm/setup.sh             # creates .env (0600) and the secrets, then update.sh
```

`setup.sh` asks three things: public address, database (host, port, name, user, name of the secret, password)
and the first person with access; passwords hidden. Everything else gets a default (host port 38090, no
backup command), changeable in the overview, with options or later with `settings.sh`. Before creating anything it
checks the sign-in to the database (`select 1` in a throwaway container `mariadb:12.3`). If it fails, you can correct
the details in the dialog or have database and user created. For that you enter the administrator access once. The
script generates the password for the newsletter user and checks the sign-in with it. With `--yes` the script aborts
on a sign-in error. `--skip-checks` skips the check. An existing database secret stays
unchanged. From this come the
`.env` in the project folder (also `DB_HOST`, `DB_PORT`, `DB_NAME`, `DB_USER`) and the secrets
`newsletter_db_password` (only the password; the connection is without TLS), `newsletter_encryption_key` (key for the
secrets in the database, newly generated or from `--encryption-key-file`; never delete). The key of the website
connection and Turnstile Secret Keys are not in secrets but in the administration (settings or on the respective
form). Passwords are never in the `.env`. Afterwards it shows the
dry run of `update.sh` and rolls out after asking. It never overwrites an existing `.env` or existing
secrets; if a run aborts after creating the secrets, continue with `--keep-secrets`.

If Docker rejects a change during rollout with “update out of sequence” (Swarm is just writing to the service
itself), `update.sh` repeats the step itself. If it persists, it names the next command (`update.sh --redeploy`).

Without prompts (all details as options, passwords from files with mode 600; `--help` lists all):

```sh
deploy/swarm/setup.sh --yes --tag sha-<short> \
  --public-url https://newsletter.example.test --port 38090 \
  --db-host db.example.test --db-password-file /root/newsletter-db-pw \
  --admin-email verwaltung@example.test --admin-name "Verwaltung"
```

`--tag` fixes the state if needed. Without the option the release channel from `.env` applies.
`--admin-email` and `--admin-name` create the first access after rollout. In the dialog you can postpone this
and set up the proxy first. The setup link is valid for 60 minutes. Then the first person sets up the outgoing mail
server with sender in the administration under “Mailserver” and sends “Test-Mail an mich”.

For the trial run without real sending, first create a mail server pointing to a Mailpit in the administration (server
of the Mailpit, port 1025, encryption “Keine”, without a user) and only after step 5 (“Click through”) create the
real outgoing mail server as a further mail server, make it the default and delete the Mailpit (step 7).

**Existing installation:** update only from v0.12.0; older installations first to v0.16.0 (the takeover of old
`.env` values and the switch from `newsletter_database_url` to `newsletter_db_password` runs there). From v0.12.0 the
next `update.sh` needs no manual work. Outgoing mail server, sender, addresses and website connection are in the
database; the program no longer reads old lines for them in the `.env` (`SMTP_*`, `NEWSLETTER_SENDER_NAME`,
`NEWSLETTER_SEND_PER_*`, `NEWSLETTER_REPORT_TO` and similar). They do no harm, `settings.sh --check` names them
as a hint, `update.sh` offers the tidy-up once, and by hand you tidy up like this (with a backup):

```sh
deploy/swarm/settings.sh --cleanup                                  # or in the menu “Alte Zeilen aufräumen”
docker secret rm newsletter_smtp_pass                               # if present; the stack no longer mounts it
docker secret rm newsletter_database_url newsletter_database_url_ohne_tls   # if present
```

The tag is always fixed: `sha-<short>` (every state of `main`) or a release `1.2.3`. Without `--tag`, `update.sh`
takes the build behind `latest` and writes its `sha-<short>` into `.env`.

### Smoke after rollout

```sh
docker service ls --filter name=newsletter_         # newsletter_app 1/1, newsletter_migrate 0/0
docker service logs --tail 50 newsletter_app        # no errors
curl -fsS https://<public address>/ready            # {"status":"ok"}
```

Then step 5 (“Click through”) with an invented address. Before rollout,
`scripts/swarm-smoke.sh` (`make smoke-swarm`) checks the same flow on a throwaway Swarm: `setup.sh --dry-run`,
first installation with `setup.sh --yes` including the first administrator, signup up to the mail in Mailpit,
`settings.sh --set` with `update.sh --redeploy`, update, rollback. CI runs it on every push.

### Changing settings

```sh
cd /srv/newsletter
deploy/swarm/settings.sh                            # menu (whiptail): groups, check, save, apply
deploy/swarm/settings.sh --set NEWSLETTER_SWARM_PORT=38091                  # without the menu
deploy/swarm/settings.sh --check                    # check the whole .env
deploy/swarm/update.sh --redeploy --dry-run         # shows what would be rolled out
deploy/swarm/update.sh --redeploy                   # same state, new values, rolling
```

`settings.sh` checks type and limits (table `deploy/swarm/config-registry.tsv`, explanations with `--info KEY`),
rejects unknown variables and secrets, puts values with spaces in quotes and saves atomically
with mode 0600; before that `.env.bak.YYYYMMDD-HHMMSS` is created. `--set` never rolls out; in the menu “Anwenden”
rolls out only after confirmation (`update.sh --redeploy`). Only what takes effect after the first start is offered;
everything else is in the administration. Changing secrets: [BETRIEB.md](BETRIEB.md#secrets-never-in-env).

### Operating files and git folder

`update.sh` (Swarm and Compose, both channels) first fetches the new state of the operating files itself, shows what
changes in them, and restarts itself once with the new script. Channel `rolling` follows the branch `deploy`,
`stable` the script state of the release (`deploy-<version>`; with `--tag` the scripts stay as they are).
`--dry-run` changes nothing. If GitHub is unreachable, it aborts with a message; `--no-fetch` then works with the
existing files. `--rollback` and `--redeploy` never fetch anything.

If git may not read the folder (usually: it belongs to another user), `update.sh` aborts and changes nothing:
run it as the owner of the folder or `git config --global --add safe.directory /srv/newsletter`. A folder without
`.git` fetches nothing and says so.

**Local changes** to operating files:

| Case | Result |
| --- | --- |
| Content as in the new state | is taken over |
| changed elsewhere than the new state | stays, is named on every run |
| Conflict (same lines, deleted here, only staged) | abort before any change, files are named |
| own commits on `deploy` | abort: first hand them back as a pull request |

After a conflict: save the change elsewhere, `git checkout -- DATEI`, run `update.sh` again. Fetching never touches
`.env`, override files, `backups/` and the data.

**Git folder:** it is kept small by itself in the process (only `deploy`, without history, under 1 MB); the size
before and after is in the output. Old full clones are shrunk on the first run. It is not shrunk if
there are own commits, a stash, a further worktree or a further remote there; the output names what
was found. In a folder with source code or without `.env` this never happens.

**Once for an installation from before:** its `update.sh` does not yet fetch anything itself in the channel `rolling`.
Run `scripts/pull-deploy.sh` once (if the script does not exist there: `git pull --ff-only`), then `update.sh` as
usual. In the channel `stable` the new procedure arrives with the next release.

`backups/` grows separately: the last 14 built-in backups are kept. Fewer:
`deploy/swarm/settings.sh --set NEWSLETTER_BACKUP_KEEP=7` (takes effect with the next backup).
Nothing has to be entered before the first start; an existing entry in `.env` stays valid.

### Update

**git pull is not needed, update.sh fetches everything itself.**

```sh
cd /srv/newsletter
deploy/swarm/update.sh --dry-run                    # list of changes, preflight check, steps
deploy/swarm/update.sh                              # fetch operating files -> preflight check -> backup -> migration -> rolling (start-first) -> /ready
```

The preflight check runs by itself as with Compose ([step 10](#10-later-update)), here as a short one-off service
`<STACK>_preflight` with the new image.

If the health check of the new state fails, Swarm rolls back by itself (`failure_action: rollback`) and
`update.sh` aborts with an error.

`NEWSLETTER_IMAGE_TAG` in `.env` only changes once the new state has been rolled out. After an abort (image,
migration, rollout) the old one is still there: fix the cause and run the same command again. Under Compose
the same applies; if the new container starts there and does not become ready, it is in `.env` as the current state,
and `update.sh --rollback` leads back.

### Rollback

- **Undo an update:** `deploy/swarm/update.sh --rollback` resets to `NEWSLETTER_IMAGE_TAG_PREVIOUS`,
  without migration. This works because migrations are expand/contract and `/ready` tolerates newer migrations.
- **To a particular state:** `deploy/swarm/update.sh --rollback --tag sha-<short>` (v0.12.0 at the earliest). With
  more than one customer, a rollback to before the customer separation aborts
  ([Rollback with several customers](#rollback-with-several-customers)).
- **Data broken:** `scripts/restore-db.sh backups/newsletter-<time>` (see [Backup](#backup)), then if
  needed `update.sh --rollback --tag <state of the backup>`.
- **To an older state with a migrated database:** the same command, see the next section.
- **Withdraw the Swarm way completely:** `docker stack rm newsletter` (the database stays), remove the entry in the
  proxy; the previous procedure keeps running unchanged.

### Rollback to an older state

Applies to Swarm (`update.sh --rollback`) and Compose (see “Rollback” above). The migrated database stays as it
is; recipients, sends and sign-ins are kept. On the old image:

- the server runs: public pages, administration, assistant via `/mcp`, running sends;
- the commands `newsletter campaign`, `benutzer`, `import` and `mcp` do **not** run (“migration N was previously
  applied but is missing”). Send and import then via the administration or the assistant;
- mail servers, sender, limits and addresses from the database apply, that is, as they were last set in the
  administration; the `.env` plays no role for them.

The next update takes up the mail servers again unchanged; drafts from the meantime go via the default.
Rehearsed from state v0.12.0 with `make update-probe` (log: `docs/abnahme/update-probe.md`).

### Backup

`update.sh` backs up by itself before every update, with `scripts/backup-db.sh`: a one-off service on this manager
reads the external MariaDB with the secret `<STACK>_db_password` and puts dump, row counts and checksums under
`backups/newsletter-<time>/` (mode 0700, the last 14; `backups/` is ignored in git). If the backup fails,
nothing is changed.

```sh
scripts/backup-db.sh                                        # back up now
sudo scripts/daily-backup.sh                                # back up every night (Compose: --compose)
scripts/restore-db.sh backups/newsletter-<time>             # replaces the database; stops the app, starts it again
scripts/restore-db.sh backups/newsletter-<time> restore_probe   # rehearsal into a new database, the app keeps running
```

- Daily backup: `setup.sh` asks about it (without dialog: `--daily-backup`), later `sudo
  scripts/daily-backup.sh`. This writes `/etc/cron.d/newsletter-daily-backup` (03:15, as the owner of the `.env`,
  the same way as before an update, so also `NEWSLETTER_BACKUP_COMMAND`); messages in
  `backups/daily-backup.log`. To switch off: delete the file. `healthcheck.sh --setup` shows whether it is set up.
  After moving the project folder, delete the file and set it up again.
- For `restore_probe` the database user needs the `CREATE` right on it
  (`GRANT ALL PRIVILEGES ON \`restore\\_%\`.* TO newsletter@'%';`); for replacing its own database its rights are
  enough.
- Own way instead of the built-in backup: `NEWSLETTER_BACKUP_COMMAND` in `.env` (exit code 0 = success), in
  single quotes, because `update.sh` reads `.env` as a shell file; `settings.sh --set` and
  `setup.sh --backup-command` write it that way.
- The dumps contain personal data: keep them encrypted also outside the server. Rehearse the restore once per
  quarter and enter it in `docs/BETRIEB.md`.

### Changes on the server

Never change things in the checkout: `update.sh` refuses the update with local changes. Instead commit to a branch
`server/<host>-<date>`, push and open it as a pull request against `main`; after the merge the
change comes back via the branch `deploy`.

### Replicas and preferred node

```sh
docker node ls                                                            # names of the nodes (settings.sh offers them for selection)
deploy/swarm/settings.sh --set NEWSLETTER_BEVORZUGTER_NODE=node-1 --set NEWSLETTER_REPLICAS=2
deploy/swarm/update.sh --redeploy
docker service ps newsletter_app-bevorzugt newsletter_app                 # where the replicas run
deploy/swarm/healthcheck.sh                                               # both services, hint when the standby is working
```

- With a preferred node there are two services: `newsletter_app-bevorzugt` runs only on this node and has its
  own port (`NEWSLETTER_BEVORZUGT_PORT`, default 38091, replicas `NEWSLETTER_BEVORZUGT_REPLICAS`);
  `newsletter_app` runs on the other nodes as a standby on the general port (`NEWSLETTER_SWARM_PORT`, default
  38090, replicas `NEWSLETTER_REPLICAS`). The Swarm needs at least two nodes for this.
- **Adjust the TLS proxy** (nginx example `deploy/proxy/nginx.conf.example`): preferred port first, general port only
  as a fallback (`backup`), plus the rate limit for signup. If the node fails, nginx takes the standby without
  intervention; when it returns, nginx calls the preferred port again. Block both ports from outside.
- On the switch to the standby, the counters of the sign-in lockout (and the other counters kept per replica) start
  over; the rate limit on the proxy keeps applying.
- There is no watchdog and no Docker socket in the stack.
- The database must be reachable from all nodes. `admin.sh anlegen` works from any manager, even if the app
  runs on another node.
- Back to free distribution: `settings.sh --unset NEWSLETTER_BEVORZUGTER_NODE`, then `update.sh --redeploy`. The script
  first rolls out the general service without the restriction and then removes `app-bevorzugt`; then take port 38091
  out of the proxy.
