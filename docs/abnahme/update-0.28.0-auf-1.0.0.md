# Update from 0.28.0 to 1.0.0 and back – trial of 2026-12-24

Run of `scripts/update-probe-1.0.py` (Compose, own containers `newsletter-rs-update028`, only Mailpit and test data).
Old image: the published 0.28.0 (`ghcr.io/magicalwig34653/newsletter-rs:sha-d84b72e`). New image: built from commit
`24f00ddc` (state with `main` of the afternoon of 24.12.) (linux/arm64).

Result: **passed**. Recipients, consent proofs including history, activity history, sends (also the scheduled one), forms,
tags, roles, accesses, mail servers, templates, media, settings, texts of the signup page and links already sent stay the
same after the update, after going back with `deploy/compose/update.sh --rollback` and after the second update; after
every step a new send goes out.

The same procedure in Swarm (`--swarm`, throwaway Swarm in its own container, linux/amd64 on GitHub, run 51623294009 on
commit `9f1c63a3`) has also **passed**: update with `deploy/swarm/update.sh`, way back with `--rollback`, second update.

The operating files under `deploy/` are unchanged since 0.28.0.
The database changes since 0.28.0 (0089 to 0093) run along with the update; going back starts 0.28.0 with the same,
already changed database.

```
[15:56:49] 1. Installation of v0.28.0 (published image sha-d84b72e, arm64)
[15:56:58]   ok: 0.28.0: /health {"status":"ok","version":"0.1.0"}
[15:57:01] Test data on 0.28.0: mail server, settings, logo, forms, tags, people, three campaigns
[15:57:01]   ok: signup neu@example.test accepted (200)
[15:57:01]   ok: confirmation link confirms neu@example.test
[15:57:01]   ok: signup offen@example.test accepted (200)
[15:57:01]   ok: signup alt-abgemeldet@example.test accepted (200)
[15:57:01]   ok: alt-abgemeldet@example.test signs up again
[15:57:01]   ok: the earlier consent proof is kept in the history
[15:57:03]   ok: 0.28.0: signup page shows 'Neues aus der Beispielpraxis'
[15:57:03]   ok: 0.28.0: signup page shows 'Sprechzeiten, Impftermine'
[15:57:03]   ok: 0.28.0: signup page shows 'Jetzt eintragen'
[15:57:03]   ok: 0.28.0: unsubscribe link from a mail sent before the update is valid
[15:57:03]   ok: 0.28.0: confirmation link sent before the update is valid
[15:57:03]   ok: 0.28.0: logo link in sent mails answers
[15:57:03]   ok: 0.28.0: page /subscribe answers
[15:57:03]   ok: 0.28.0: page /unsubscribe answers
[15:57:03]   ok: 0.28.0: page /admin answers
[15:57:04] 2. Update to 1.0.0: new deployment files and new image, same .env and database
[15:57:05]   ok: 1.0.0: /health {"status":"ok","version":"1.0.0"}
[15:57:05]   ok: the program reports version 1.0.0
[15:57:05]   ok: after the update: people unchanged
[15:57:05]   ok: after the update: consent proofs unchanged
[15:57:05]   ok: after the update: consent history unchanged
[15:57:05]   ok: after the update: campaigns unchanged
[15:57:05]   ok: after the update: deliveries unchanged
[15:57:05]   ok: after the update: forms unchanged
[15:57:05]   ok: after the update: tags and roles unchanged
[15:57:05]   ok: after the update: people with access unchanged
[15:57:05]   ok: after the update: mail server and senders unchanged
[15:57:05]   ok: after the update: templates and media unchanged
[15:57:05]   ok: after the update: settings unchanged
[15:57:05]   ok: after the update: signup page shows 'Neues aus der Beispielpraxis'
[15:57:05]   ok: after the update: signup page shows 'Sprechzeiten, Impftermine'
[15:57:05]   ok: after the update: signup page shows 'Jetzt eintragen'
[15:57:05]   ok: after the update: unsubscribe link from a mail sent before the update is valid
[15:57:05]   ok: after the update: confirmation link sent before the update is valid
[15:57:05]   ok: after the update: logo link in sent mails answers
[15:57:05]   ok: after the update: page /subscribe answers
[15:57:05]   ok: after the update: page /unsubscribe answers
[15:57:05]   ok: after the update: page /admin answers
[15:57:05]   ok: after the update: planned campaign is still planned
[15:57:05]   ok: after the update: test mail of the old draft
[15:57:09]   ok: after the update: new campaign reaches alt-2 exactly once
[15:57:10] 3. Way back: deploy/compose/update.sh --rollback --tag sha-d84b72e
[15:57:16]   ok: rollback: /health {"status":"ok","version":"0.1.0"}
[15:57:16]   ok: rollback: the app runs the 0.28.0 image again
[15:57:17]   ok: after the rollback: people unchanged
[15:57:17]   ok: after the rollback: consent proofs unchanged
[15:57:17]   ok: after the rollback: consent history unchanged
[15:57:17]   ok: after the rollback: campaigns unchanged
[15:57:17]   ok: after the rollback: deliveries unchanged
[15:57:17]   ok: after the rollback: forms unchanged
[15:57:17]   ok: after the rollback: tags and roles unchanged
[15:57:17]   ok: after the rollback: people with access unchanged
[15:57:17]   ok: after the rollback: mail server and senders unchanged
[15:57:17]   ok: after the rollback: templates and media unchanged
[15:57:17]   ok: after the rollback: settings unchanged
[15:57:17]   ok: after the rollback: signup page shows 'Neues aus der Beispielpraxis'
[15:57:17]   ok: after the rollback: signup page shows 'Sprechzeiten, Impftermine'
[15:57:17]   ok: after the rollback: signup page shows 'Jetzt eintragen'
[15:57:17]   ok: after the rollback: unsubscribe link from a mail sent before the update is valid
[15:57:17]   ok: after the rollback: confirmation link sent before the update is valid
[15:57:17]   ok: after the rollback: logo link in sent mails answers
[15:57:17]   ok: after the rollback: page /subscribe answers
[15:57:17]   ok: after the rollback: page /unsubscribe answers
[15:57:17]   ok: after the rollback: page /admin answers
[15:57:21]   ok: after the rollback: new campaign reaches alt-2 exactly once
[15:57:21]   ok: signup rueckweg@example.test accepted (200)
[15:57:22] 4. Update to 1.0.0 a second time
[15:57:24]   ok: second update: /health {"status":"ok","version":"1.0.0"}
[15:57:24]   ok: second update: version 1.0.0
[15:57:24]   ok: after the second update: people unchanged
[15:57:24]   ok: after the second update: consent proofs unchanged
[15:57:24]   ok: after the second update: consent history unchanged
[15:57:24]   ok: after the second update: campaigns unchanged
[15:57:24]   ok: after the second update: deliveries unchanged
[15:57:24]   ok: after the second update: forms unchanged
[15:57:24]   ok: after the second update: tags and roles unchanged
[15:57:24]   ok: after the second update: people with access unchanged
[15:57:24]   ok: after the second update: mail server and senders unchanged
[15:57:24]   ok: after the second update: templates and media unchanged
[15:57:24]   ok: after the second update: settings unchanged
[15:57:24]   ok: after the second update: signup page shows 'Neues aus der Beispielpraxis'
[15:57:24]   ok: after the second update: signup page shows 'Sprechzeiten, Impftermine'
[15:57:24]   ok: after the second update: signup page shows 'Jetzt eintragen'
[15:57:24]   ok: after the second update: unsubscribe link from a mail sent before the update is valid
[15:57:24]   ok: after the second update: confirmation link sent before the update is valid
[15:57:24]   ok: after the second update: logo link in sent mails answers
[15:57:24]   ok: after the second update: page /subscribe answers
[15:57:24]   ok: after the second update: page /unsubscribe answers
[15:57:24]   ok: after the second update: page /admin answers
[15:57:29]   ok: after the second update: new campaign reaches alt-2 exactly once
[15:57:29] PASSED: update from 0.28.0, way back and second update keep data, settings, links and sending
```
