# Update from 0.29.0 to 1.0.0 and back – trial of 2026-12-24

Run of `scripts/update-probe-1.0.py --from=v0.29.0` on GitHub (linux/amd64, run 51638761352, commit `7199aefc`,
only Mailpit and test data). Old image: the published 0.29.0 (`ghcr.io/magicalwig34653/newsletter-rs:sha-69cfef3`).
New image: built from the commit of the run.

Result: **passed**, with Compose and in the throwaway Swarm (`--swarm`). Steps for each way:

1. Install 0.29.0 and fill it with test data (also the published signup page).
2. Update to 1.0.0.
3. Back to 0.29.0 with `deploy/compose/update.sh --rollback` or `deploy/swarm/update.sh --rollback`.
4. Update to 1.0.0 a second time.

After every step, recipients, consent proofs including history, sends (also the scheduled one), deliveries, forms, tags
and roles, accesses, mail servers and senders, templates and media, settings, the texts of the signup page and links
already sent are unchanged, and a new send arrives exactly once.

Compared with 0.29.0 there is no new database change.
