# Sending in the name of another domain

As of 23.12.2026, card D0973A91. The own signature is built (page „Absender“, card CE415332,
`senders.md`), the return address and fetching the bounces with card A4F0A6C5. The images below are the old
drafts. Example values under `example.test`.

## 1. What it is about

Through an existing mail server (e.g. `versand@absender.example.test`) a newsletter is to go out as
`post@verein.example.test`. For it to arrive, the other domain has to allow that. The program says which
DNS entries have to go there, and checks them (as Mailchimp does).

## 2. What already exists (is not built anew)

| Already there | What for |
|---|---|
| Own sender per customer on a shared mail server, sender in the own mail server | **Here** the other address is entered. No second field, no new page. |
| DNS check on „Mailserver“ (SPF, DKIM, DMARC, MX), card 535C313E | Shows per entry whether it is right and what has to be entered. Is extended by the own signature. |
| „Adresse in E-Mails“ in the settings (own subaddress via DNS or through the PHP SDK) | Concerns only the **links** in the mails, not the sender. Stays as it is. |
| Reading bounces (concept FBE7AD78, `zustellung.md` section 3; built with A4F0A6C5) | Needs bounces to land in the mail server's mailbox (section 3, item 3). |

## 3. Proposal

1. **Own signature (DKIM) per sender domain and customer.** As soon as the sender address has a different domain than
   the mail server's account, the program generates a key pair (RSA 2048). The private key lies
   encrypted in the database (like the mail server passwords) and is never shown. Every mail to readers is
   signed with it.
2. **One mandatory entry, one recommended.** The other domain needs no more:

   | Entry | Name | Value | What for |
   |---|---|---|---|
   | TXT (mandatory) | `nl1._domainkey.verein.example.test` | `v=DKIM1; k=rsa; p=…` (comes ready from the program) | signature verifiable, DMARC passes |
   | TXT (recommended, if there is none yet) | `_dmarc.verein.example.test` | `v=DMARC1; p=none` | required by Google and Yahoo |

3. **Return address (Return-Path) at the mail server's mailbox, but only with a matching signature.** If the
   sender address is on a different domain than the account, the envelope sender (`MAIL FROM`) is the mail
   server's account (the bounce mailbox if one is set up, otherwise the SMTP user, in each case only if it is
   an address). „From“ remains the sender domain. This only happens if the program signs itself
   **and** exactly this key is in the DNS of the sender domain: otherwise DMARC would pass neither via SPF (different
   domain) nor via DKIM. If the entry is not there or the DNS cannot be read, the envelope sender remains the
   sender address, as before. The same applies to the way „Schlüssel vom Mail-Anbieter“, because the program cannot
   check the signature there. With a matching signature the other domain needs **no** SPF entry;
   the page „Absender“ says so. Own Return-Path subaddresses (as at Mailchimp) would be a later extension
   with an MX entry and an own mailbox per customer; for DMARC they bring nothing that the signature does not already
   achieve.
4. **Instructions to pass on.** „Einträge kopieren“ delivers a ready text for the person who manages the domain.
   If the customer also has an own subaddress for links, its entry is included.
5. **Check.** „Jetzt prüfen“ compares the published key with the own one. States as for the other
   entries: fine, notice, missing. When sending with a missing entry the program **warns**, it does not block.
6. **For assistants (MCP):** the same DNS check delivers the values to be entered; no new tool is
   needed.

*Check here:* this is what the check for another domain would look like (draft, not built). Is it understandable what has to be entered
at the domain?

![Test connection with another sender domain, desktop](../bilder/send-as-concept/fremde-domain-desktop.webp)

![Test connection with another sender domain, phone](../bilder/send-as-concept/fremde-domain-phone.webp)

## 4. Limits you need to know beforehand

- **The mail provider must allow foreign senders.** Many mailboxes reject a foreign „From“ address. Only the
  test mail shows that; the message then says exactly this. A sending service (relay) usually allows it.
- Some providers change mails after signing. Then the signature does not pass; the test mail to an
  external mailbox shows it in the headers.
- CNAME instead of TXT (the key changes without the domain changing anything) would only work if the program itself
  could create DNS entries. Proposal: TXT; a new key gets the name `nl2`, the old one stays valid.

## 5. Questions

1. **Bounces and SPF:** Decided (Lino 23.12.2026): for a foreign domain the return address is the mail server's
   mailbox, as soon as the signature of the sender domain matches (section 3, item 3).
2. **Missing entry:** only warn (recommendation), or block sending with a foreign domain until it is right?

## 6. Technology

Key and signer are with the sender (`senders.md`, own signer following RFC 6376). `mailer.rs` decides the return address
per mail; a key that was found is valid for 5 minutes, a missing one is asked again on the next attempt. The mailbox is
only read (`EXAMINE`, `BODY.PEEK`), details in `zustellung.md` section 3. The
test `tests/e2e_teile/bounces.rs` proves envelope, „From“ and signature with Mailpit and a test name service.
