# Senders and domains alongside the mail servers

As of 21.12.2026, card CE415332 (assignment Lino, HITL 12:47 and 14:25). Example values under `example.test`.

## 1. What it is about

Lino (quoted as said, in German): „Ich stelle mir vor, dass ich neben Mailserver auch eine Domain hinzufügen kann. Ich wähle dann aus, über welchen
Mailserver das läuft und wie die Domain heißt und wie der Absender heißen soll (Domain kann sich aus dem Absender
auslesen). Und dann bekomme ich die Einträge, die ich setzen soll.“

Today sender name and sender address are part of the mail server. Every further sender address needs a
second mail server with the same credentials. Only „Verbindung testen“ shows the DNS entries, and without a ready
value for DKIM.

## 2. Proposal

1. **New page „Absender“** under Verwaltung, directly below „Mailserver“. A sender has a name, an address, optionally
   „Antworten an“, the mail server and the DKIM method. The program reads the domain from the address, it is not a
   field of its own.
2. **A mail server is now only the access:** server, port, encryption, login, limits. The fields for the
   sender are dropped there (nothing twice). „Verbindung testen“ still checks the connection; the DNS check moves
   to the sender's page (one place).
3. **Newsletters choose a sender** instead of a mail server: one default for all, another one can be chosen per
   newsletter. This is the same rule as with mail servers today (decision 9BF35111). The mail server follows
   from the sender. Open drafts follow and then need a new test mail; approved sends
   keep the checked sender.
4. **DNS entries to copy with a live check per entry** (sender's page, „Erneut prüfen“). The check is
   the existing one from `mail_check.rs`, extended by ready values:

   | Entry | Name | Value to copy | Check |
   |---|---|---|---|
   | SPF (TXT) | `verein.example.test` | known provider: its `include:` (e.g. Microsoft 365, Google, IONOS, Strato, All-Inkl, Hetzner), otherwise `a:<outgoing server>`; an existing entry is extended, not duplicated | does the entry allow the mail server? |
   | DKIM (TXT) | `nl<no>._domainkey.verein.example.test` | sign yourself: `v=DKIM1; k=rsa; p=…` ready; provider key: no value (the provider names it) | own: is exactly our key there? Provider: is there one under the selector? |
   | DMARC (TXT) | `_dmarc.verein.example.test` | `v=DMARC1; p=none; rua=mailto:<reply-to, otherwise sender address>` | present (also inherited from the main domain)? |
   | MX (optional) | `verein.example.test` | named by the mailbox provider | do replies arrive? |

   **SPF, if there is already an entry:** the row shows „Jetzt bei der Domain: v=spf1 include:a.example.test ~all“
   and as the value to copy the whole extended entry „v=spf1 include:a.example.test include:<provider> ~all“,
   never a second one.

   **DMARC reports** are technical aggregate mails. They go to „Antworten an“ if entered, otherwise to the
   sender address; the note next to it says so, the address can be changed in the copied value.

   **Return-Path:** no row of its own. The program sends with the sender address as envelope sender; its
   SPF entry covers it. Exception (card A4F0A6C5): with a foreign domain with a matching own signature
   the envelope sender is the mail server's mailbox, and SPF is then not needed (`send-as-domain.md`, item 3). Some providers (e.g. Microsoft 365, Google) set the envelope sender to their
   own domain; then only DKIM counts for DMARC, and that is exactly what the DKIM row checks. Own
   bounce subaddresses would be a later extension (concept D0973A91, question 1).
5. **Status per sender:** „verein.example.test ist eingerichtet“ (SPF, DKIM and DMARC fine), „Bei … fehlt noch:
   DKIM, DMARC“ or „noch nicht geprüft“. The result of the last check is stored; the list does not query the DNS
   on every call.
6. **Warning when sending:** test mail and approval name missing entries („Bei verein.example.test fehlt noch:
   DKIM“), but block nothing. That is also how concept D0973A91 has it.
7. **DKIM (decided, Lino 21.12. 14:25):** selectable on creation:
   - **„Das Newslettersystem unterschreibt selbst“** (suggestion): RSA 2048 per sender, the private key lies
     encrypted like the mail server passwords and is never shown. Every mail with this sender is
     signed. Selector `nl<number of the sender>`. *Deviation during the build:* not with the DKIM function of
     `lettre`, but with a small signer of our own (RFC 6376, `ring`): `lettre`'s DKIM pulled in `rsa` 0.9 and
     `curve25519-dalek` 4 with open security advisories (RUSTSEC-2023-0071, RUSTSEC-2026-0620), and
     `cargo audit` in CI flagged it. For Lino nothing changes: same signature, same DNS entry.
   - **„Schlüssel vom Mail-Anbieter“:** enter the selector (optional, otherwise the usual names), only check, do not
     sign.
8. **„Verbindung testen“ and check mail:** „Verbindung testen“ on „Mailserver“ afterwards only checks the connection
   (server, encryption, login) and in addition the sender of the default. The DNS check now exists only on the
   sender. The check mail for the DKIM signature (concept deliverability, package C) is not built and stays
   scheduled there: it shows whether the signature passes at the recipient, the DNS only whether the key is there.
9. **Deleting and key change:** deleting is not possible for the default, for a sender that a newsletter has chosen,
   and while a send with it is open; finished sends keep their report. Switching from „sign
   yourself“ to „provider“ deletes the key (notice in the dialog).
   Back to „sign yourself“ generates a new key; the page then shows the entry anew.
10. **Assistant (MCP):** `senders` (list with status), `sender_save` (create/change), `sender_dns` (entries and
   live check), `sender_default`, `sender_assign`, `sender_delete`. `mail_server_assign` is dropped, since what is chosen
   now is the sender; `mail_server_check`, like the UI, only checks the connection. Who may do what stays as for the mail servers: create, change, delete and default only whoever
   administers all newsletters; the choice per newsletter, whoever has `mailserver.verwalten` there.

## 3. Conversion without a change in sending

Migration: every mail server becomes a sender with its name, address and „Antworten an“. The sender of the
default mail server becomes the default, a newsletter's assignment points to the sender of its mail server.
Afterwards every newsletter sends with exactly the same sender through the same server as before. Existing
senders get „Schlüssel vom Mail-Anbieter“ (today the provider signs or nobody). Lino switches „sign
yourself“ on per sender as soon as they want to set the entry. The old columns remain until the
cleanup (way back to the previous image).

Mail servers that migration 0057 copied only because of an own sender per customer (same credentials,
name „label – customer“) remain for now; the migration deletes no credentials. With senders
they are superfluous: Lino moves their senders to the original server and deletes the copy. Deleting only works
once no sender points to it any more.

## 4. Images (real UI, mocked data)

*Check here:* list of senders with status per domain; the selection „Dieser Newsletter versendet als“ replaces the one on
„Mailserver“.

![Senders, desktop light](../bilder/sender-concept/liste-desktop-hell.webp)

![Senders, phone dark](../bilder/sender-concept/liste-phone-dunkel.webp)

*Check here:* creating with name, address (the domain is shown below it), mail server and DKIM method; below, the method
„Schlüssel vom Mail-Anbieter“ with selector and the state without a mail server.

![Create sender, desktop dark](../bilder/sender-concept/anlegen-desktop-dunkel.webp)

![Create sender, phone light](../bilder/sender-concept/anlegen-phone-hell.webp)

![Key from the mail provider, desktop light](../bilder/sender-concept/anbieter-desktop-hell.webp)

![No mail server yet, phone dark](../bilder/sender-concept/leer-phone-dunkel.webp)

*Check here:* DNS entries with „Kopieren“ and check result per entry.

![DNS entries, desktop light](../bilder/sender-concept/dns-desktop-hell.webp)

![DNS entries, phone dark](../bilder/sender-concept/dns-phone-dunkel.webp)

## 5. Open for Lino

No question on DKIM (decided). For the concept itself a yes is enough; the merge waits for it. Lino sets DNS entries
themselves, there is no deploy.
