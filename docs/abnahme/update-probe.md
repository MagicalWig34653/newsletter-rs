# Update probe: from the oldest supported state v0.12.0 and back (card 6126F783)

`make update-probe` (`scripts/update-probe.sh compose|swarm`): installation with the operating files of **v0.12.0**
and the published image `newsletter-rs:sha-f232ead` (the tag `sha-<short>` of the release tag; with `ALT_REF` and
`ALT_ABBILD` another state can be chosen). The old state creates the mail server on first start from `SMTP_*`
(STARTTLS, user, encrypted password), plus old data (3 subscribed recipients, 1 unsubscribed,
1 cleaned, 1 unconfirmed, 1 finished send, 1 send at the daily limit, 1 draft). Then update to the
current tree, way back to the old image with a migrated database, update again. Only Mailpit and `example.test`.

It is checked that nothing gets lost:

- Recipients, send state and check figures (subscriptions, tokens, old links) are unchanged after update and way back.
- The mail server including the encrypted password is in the database byte for byte as before; the permission for mail servers
  in the own network (setting of the administration) remains.
- The old `SMTP_*` lines in `.env` (and under Swarm the secret `smtp_pass`) are no longer read and no
  longer passed to the app; the cleanup according to the guide (`settings.sh --unset`, `docker secret rm`) works without errors.
- The way back to v0.12.0 runs (the commands `campaign`/`benutzer`/`import` reject the newer database, the server
  runs); a person created there and a send written there are completely there after the next update.

Installations older than v0.12.0 go to v0.16.0 first; there the takeover of old `.env` values runs. This path
is no longer checked (since the removal of the transition paths, card 6126F783: no takeover of `SMTP_*` & co., no
conversion of `<STACK>_database_url`, no watchdog service).

## Log

Run on 21.12.2026 (arm64, image built from state 8f581ccb, scripts state 7bddc3df), starting state v0.12.0
(`ghcr.io/magicalwig34653/newsletter-rs:sha-f232ead`):

- **Compose: green.** Installation with the files of v0.12.0, mail server created on first start from `SMTP_*`, 6 contacts,
  3 newsletters, 4 sent, 2 open. After the update: the same mail server (encrypted password unchanged), existing data
  preserved, signup and continued sending work. Way back to `sha-f232ead` and update again without loss (8 contacts,
  5 newsletters, 12 sent, 0 open).
- **Swarm: green.** Throwaway Swarm, old `setup.sh`, update with `update.sh --dry-run` and `--tag … --yes` without manual work,
  way back with `update.sh --rollback`, update again, afterwards cleanup as in the guide (remove secret `smtp_pass`, old
  lines from `.env`); same final figures.
- The probe itself had to be adapted for v0.12.0: the old checkout needs `scripts/swarm-deploy.sh`, the
  check session needs a customer membership and a fresh confirmation, mails from the administration the header
  `X-Mail-Bestaetigt`, and in Swarm the start of `setup.sh` (without `SMTP_*`) already counts as the one-time takeover.
