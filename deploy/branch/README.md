# Branch deploy

Operating files only, generated from `main` (`.github/workflows/deploy-branch.yml`). Do not develop here.
All scripts have a terminal interface (`whiptail`, otherwise line mode) and run without a terminal with options
(`--help`, `--yes`, `--no-tui`).

**Update:** `deploy/swarm/update.sh` or `deploy/compose/update.sh`. git pull is not needed, update.sh fetches everything itself. In detail: `docs/deploy-anleitung.md`; values, secrets, backup: `docs/BETRIEB.md`.

## With Docker Compose (all in one: app, database, test mail server)

```
git clone --depth 1 --single-branch -b deploy https://github.com/MagicalWig34653/newsletter-rs.git /srv/newsletter && cd /srv/newsletter
deploy/compose/setup.sh
deploy/compose/healthcheck.sh
```

`setup.sh` only asks for the public address and the e-mail address of the first person with access. It generates the
passwords and the key for the secrets in the database itself (`.env`, mode 0600, include it in the backup), starts
everything and creates the first access. `deploy/proxy/nginx.conf.example` shows the TLS proxy in front.

## With Docker Swarm (external MariaDB, Docker secrets)

```
git clone --depth 1 --single-branch -b deploy https://github.com/MagicalWig34653/newsletter-rs.git /srv/newsletter && cd /srv/newsletter
deploy/swarm/setup.sh
deploy/swarm/healthcheck.sh
```

Three questions: address, database (host and password), first person with access. `setup.sh` creates the secrets,
among them `newsletter_encryption_key` (key for the secrets in the database, never delete). The app runs on the
host port `NEWSLETTER_SWARM_PORT` (default 38090); the TLS proxy forwards to `http://127.0.0.1:38090`.
Without prompts: `setup.sh --yes --domain …` and further options (`setup.sh --help`).

## Outgoing mail server and sender

Not in `.env`: after the first sign-in, create it in the administration under “Mailserver” and send
“Test-Mail an mich”. Until then no mails go out.

## Afterwards

- Settings: `deploy/<swarm|compose>/settings.sh` (menu) or `settings.sh --set KEY=WERT`, then `update.sh --redeploy`.
- Update: `update.sh` first fetches the new scripts and templates itself (`--no-fetch` skips this), shows “Was ist neu”, asks once, backs up and rolls out (`--dry-run` only shows). Rollback: `update.sh --rollback`.
- State and version: `healthcheck.sh`. Further access: `admin.sh anlegen --email … --name …`.
- Backup: `scripts/backup-db.sh` (Compose: `deploy/compose/backup.sh`), to `backups/`, `--keep N`; restore with
  `scripts/restore-db.sh <folder>` (Compose: `deploy/compose/restore.sh <folder>`), after confirmation.

Bash 4.4 or newer; for the interface `whiptail` (`apt install whiptail`). The tables
`deploy/swarm/config-registry.tsv` and `config-help.tsv` belong to `settings.sh`.

Changes on the server (e.g. stack adjustment): commit to a branch `server/<host>-<date>`, push and
open as a pull request against `main`. `update.sh` keeps local changes as long as they do not contradict the new
state and names them on every run; on a conflict it stops before any change.
