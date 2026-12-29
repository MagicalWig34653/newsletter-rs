# Questions during setup – with reasons

As of 7 Dec 2026 (card 1EC18CA9). Principle: only what the server cannot know itself is asked. Everything else
has a default or is set in the browser after the first sign-in. Images of all screens: `docs/bilder/deploy/`
(`scripts/bilder-setup.sh` for Compose, `scripts/bilder-swarm.sh` for the real Swarm; light and dark).

## How counting works

The display “2 von 3” counts **topics**, not input fields: Compose has two topics with two inputs, the Swarm three
topics with eight inputs (the database has six, the title of the dialog names the part). The password
is asked once, hidden: it is an existing password, not a newly invented one.

## Compose (`deploy/compose/setup.sh`) – two topics

| # | Question | Why it is necessary | Default / later |
|---|---|---|---|
| 1 | At which address is the newsletter reachable? | All links in the mails and the origin of the passkeys are derived from it; the server does not know it. | none; later `settings.sh` |
| 2 | E-mail address of the first person with access | Without access nobody can open the administration; the person gets a link and chooses password or passkey there (the first person: passkey). | empty = later with `admin.sh` |

## Swarm (`deploy/swarm/setup.sh`) – three topics

As above, plus: **database**, the same questions as with Todolino: host, port (default 3306), name and user
(default `newsletter`), name of the Swarm secret (default `<STACK>_db_password`) and the password. Before creating
anything the script checks the sign-in (`select 1` in a throwaway container). The MariaDB lies outside the stack,
so it cannot be generated.

## Deliberately not asked

| Item | Where it is instead |
|---|---|
| Outgoing mail server, sender name and address, send limits | administration → Mailserver, with “Test-Mail an mich” |
| Database passwords (Compose), keys, secrets | are generated (`.env` mode 0600, never in the output) |
| Port, backup | default values; options and `settings.sh` |
| Report to, test addresses, proxies, website key | options during setup; later in the administration |
| Image state | the build behind `latest` (or `--tag`) |

Without a terminal all options still apply (`--yes --domain … --db-host …`); tested in `scripts/test-deploy-skripte.sh`.
