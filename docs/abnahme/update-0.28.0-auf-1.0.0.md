# Update von 0.28.0 auf 1.0.0 und zurück – Probe vom 2026-12-24

Lauf von `scripts/update-probe-1.0.py` (Compose, eigene Container `newsletter-rs-update028`, nur Mailpit und Testdaten).
Altes Abbild: das veröffentlichte 0.28.0 (`ghcr.io/magicalwig34653/newsletter-rs:sha-d84b72e`). Neues Abbild: aus Commit
`24f00ddc` gebaut (Stand mit `main` vom 24.12. nachmittags) (linux/arm64).

Ergebnis: **bestanden**. Empfänger, Einwilligungs-Nachweise samt Historie, Verlauf, Versände (auch der geplante), Formulare, Tags, Rollen, Zugänge,
Mailserver, Vorlagen, Medien, Einstellungen, Texte der Anmeldeseite und schon verschickte Links bleiben nach dem
Update, nach dem Rückweg mit `deploy/compose/update.sh --rollback` und nach dem zweiten Update gleich; nach jedem Schritt
geht ein neuer Versand raus.

Derselbe Ablauf im Swarm (`--swarm`, Wegwerf-Swarm in einem eigenen Container, linux/amd64 auf GitHub, Lauf
51623294009 auf Commit `9f1c63a3`) ist ebenfalls **bestanden**: Update mit `deploy/swarm/update.sh`, Rückweg mit
`--rollback`, zweites Update.

Die Betriebsdateien unter `deploy/` sind seit 0.28.0 unverändert.
Die Datenbankänderungen seit 0.28.0 (0089 bis 0093) laufen beim Update mit; der Rückweg startet 0.28.0 mit
derselben, bereits geänderten Datenbank.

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
