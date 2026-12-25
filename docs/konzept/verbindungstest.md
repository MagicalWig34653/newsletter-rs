# Test connection: mail server and sender domain (card 535C313E)

Internal short concept, as of 20.12.2026.

**Where:** one button „Verbindung testen“ per mail server on the page „Mailserver“, no second place. The same report
via the assistant (`mail_server_check`).

**Connection:** resolve the server name, establish the connection, encryption, login, check the sender. For the sender
only `MAIL FROM` is announced and immediately withdrawn; no recipient, no content, no mail. What is checked is the
stored state, never unsaved entries from the dialog: this way nobody can send the stored password to a different
target. Targets in the own or a private network stay blocked as when sending.

**Animation** following Timetrack (`CheckStepper.svelte`): while the one request is running, all steps wait; afterwards
they appear one after another with the measured duration. Whoever has set reduced motion sees them immediately.

**DNS of the sender domain** (domain of the sender address that the chosen customer uses):

| Entry | Fine | Otherwise |
|---|---|---|
| SPF | exactly one `v=spf1` that allows the address of the outgoing server | missing / check; the mail provider names the value |
| DKIM | key under the selector (without one given: usual names) | without selector „offen“, with selector „fehlt“ |
| DMARC | `v=DMARC1` on the domain or above | missing: `_dmarc` TXT `v=DMARC1; p=none` |
| MX | domain accepts mail | missing: replies would not arrive |

„Offen“ means: cannot be queried or determined, never „missing“. Values that only the mail provider knows are not
invented.

**Rights:** `mailserver.verwalten`, as for the test mail. For shared servers customers see no address, no port
and no user.

**Not included:** PTR and blocklists (card B4361309), own DKIM keys per foreign domain (card D0973A91).
