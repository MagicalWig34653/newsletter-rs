# Checking deliverability: per mail server and before sending

As of 19.12.2026, card B4361309. Accepted; package B (spam assessment) is built, A and C are outstanding. Since 20.12.
“Verbindung testen” on “Mailserver” checks the SPF, DKIM, DMARC and MX records (card 535C313E, `verbindungstest.md`);
from package A the daily check and the reference in “Noch offen” remain. Shared page “Zustellung” with the
delivery analysis (card FBE7AD78, `zustellung.md`). Example values under `example.test`; the pictures are drafts.

## 1. What it is about

Two questions, answered before sending:

1. **Can our sender address be trusted?** Per mail server: is the domain set up so that large
   mailbox providers accept the mail? Since 2024 Google and Yahoo require SPF, DKIM, DMARC and
   one-click unsubscribe for large volumes. The program already sends one-click unsubscribe along.
2. **Does this newsletter look like junk mail?** Per draft: a spam assessment before approval.

Today the page “Mailserver” only explains what SPF, DKIM and DMARC are, and asks you to check for yourself in the headers of a
test mail.

## 2. Recommendation in brief

- Check on the page **“Zustellung”**, one card per mail server: SPF, DKIM, DMARC, reverse resolution,
  block lists and reply address, in everyday language with “Was tun?”.
- Spam assessment **at the draft** in the box “Test und Freigabe”, from **own rules in the program**: traffic light and
  concrete notes, no score. It only warns and blocks nothing.
- **No external checking service.** No content leaves the server, except for the mails that go to the
  outgoing mail server anyway.

## 3. Check per mail server

| Check (as it is shown) | Technically | From the domain alone | With check mail |
|---|---|---|---|
| The outgoing server may send for the domain | SPF | record present, exactly one, valid | confirmed, if the mailbox checked it on receipt |
| The mails are signed | DKIM | not checkable (the name of the key is only in the mail) | signature recalculated ourselves, does it match the sender |
| Rule against forged senders | DMARC | record present, strength of the rule | additionally: do SPF or DKIM match the sender |
| The outgoing server identifies itself correctly | reverse resolution (PTR) | not checkable (the sending address is only in the mail) | a name belongs to the address, and the name leads back to the same address |
| Is on no block list | DNS block lists (section 3a) | not checkable (likewise) | sending address queried at every enabled list |
| Replies to the domain arrive | MX | record present | – |

States per row: in order, note, missing, not checkable. Never “alles in Ordnung” as long as one point is not
checkable; then it says “Teilweise geprüft”. So “Alles in Ordnung” only appears when all six rows are checked and
in order (block lists: every enabled list has answered). Below it says what was checked and
which lists were asked.

**Sending address.** Reverse resolution and block lists need the public IP address from which the
outgoing server actually delivers. That is often not the address the program hands the mail to. It is therefore
not guessed but read from the headers of the check mail (receipt note of our own mailbox). If there is no
public address there (delivery within the same provider), both rows say “nicht geprüft”. If the
address belongs to the mail provider, the “Was tun?” reads: report it to the provider; the “Anleitung kopieren” then names the
address and the finding.

**Check mail.** “Jetzt prüfen” asks for confirmation as before every mail from the administration, then queries the domain's records and sends a short mail to **our own sender address**.
It is fetched from the mailbox entered for retrieval. If that is a different one (alias, own
bounce mailbox) and the mail does not arrive there within 10 minutes, it says “Prüf-Mail nicht im abgerufenen
Postfach angekommen” with the reference to the mail server; all rows that need the mail stay “nicht geprüft”. Until package C is built, the button only checks the records, without a confirmation prompt. The program fetches it again via the retrieval
from the delivery analysis (IMAP, with POP3 as fallback) and reads the signature and the check note. It loads only this one mail,
recognised by its identifier. Limit: if a provider delivers mail to itself without checking, the note on
SPF is missing. Then it says that the record is there but was not confirmed on receipt.

**When.** By hand via “Jetzt prüfen”; once a day the records and, with the last read sending address,
reverse resolution and block lists (no mail). If the mail server is
changed, the result counts as “noch nicht geprüft”. An open point also appears in the overview under
“Noch offen”, as a reference to this page.

**Instructions.** “Anleitung kopieren” delivers a short text for the person who manages the domain: which
record, under which name. The program only proposes a finished value for DMARC (entry rule
`p=none`); only the mail provider knows the SPF and DKIM value.

*Check here:* Is it understandable without explanation what is open and who has to do something?

![Page “Zustellung” with an open point, desktop](../bilder/zustellbarkeit-konzept/01-zustellung-offen-rechner.png)

![Page “Zustellung” with an open point, phone](../bilder/zustellbarkeit-konzept/01-zustellung-offen-handy.png)

*Check here:* The confirmation prompt before the check mail (question 3).

![Confirmation prompt before the check mail, desktop](../bilder/zustellbarkeit-konzept/02-pruef-mail-rueckfrage-rechner.png)

![Confirmation prompt before the check mail, phone](../bilder/zustellbarkeit-konzept/02-pruef-mail-rueckfrage-handy.png)

*Check here:* This is what it looks like after the check when everything is right.

![Everything in order, desktop](../bilder/zustellbarkeit-konzept/03-zustellung-ok-rechner.png)

![Everything in order, phone](../bilder/zustellbarkeit-konzept/03-zustellung-ok-handy.png)

*Check here:* Never checked, running, partial, error, without right, no mail server.

![Further states, desktop](../bilder/zustellbarkeit-konzept/04-zustellung-zustaende-rechner.png)

![Further states, phone](../bilder/zustellbarkeit-konzept/04-zustellung-zustaende-handy.png)

### 3a. Block lists

A DNS block list is queried by looking up the reversed sending address as a name under the list.
This way only the public address of the outgoing server goes to the operator, **no content and no recipients**.

**Three rules so that “clean” is never shown wrongly:**

1. **Counter-check before every query:** the test entry `127.0.0.2` must come back as listed and `127.0.0.1`
   not (RFC 5782). Otherwise the list is “nicht geprüft”.
2. **Error answers are not a result:** Spamhaus answers with `127.255.255.254` to requests via public
   name servers (e.g. 8.8.8.8), with `.252` for a wrong list name and with `.255` for too many requests. All
   three mean “nicht geprüft”, never “listed” and never “clean”.
3. **Timeout or outage** likewise means “nicht geprüft”.

**Terms of use** (read on 19.12.2026):

| List | Terms | Consequence |
|---|---|---|
| SpamCop (`bl.spamcop.net`) | Free to use, donation requested; “without warranty”. It says nothing about commercial use. The operator itself calls the list aggressive. | A hit is a note, not a “Fehlt”. |
| Spamhaus (`zen.spamhaus.org`) | Free access only for **non-commercial** use by small and medium organisations, not via public name servers. Otherwise a data service with subscription or access key; whether a free key may be used commercially is not stated on the pages read. | Do not enable for a business's newsletter without clarification. |

Sources: <https://www.spamhaus.org/blocklists/dnsbl-fair-use-policy/>, <https://www.spamhaus.org/faqs/dnsbl-usage/>,
<https://www.spamcop.net/bl.shtml>, <https://www.spamcop.net/fom-serve/cache/299.html>.

**Name server:** the server's name server is asked. If it is a public one, the counter-check shows that, and
the row says: “Spamhaus nicht geprüft: Der Namensdienst des Servers wird nicht angenommen. Bitte die technische
Betreuung informieren.” An own name server just for this is not included.

## 4. Spam assessment before sending

Result: **Unauffällig**, **n Hinweise** or **Bitte ansehen**. Every note names the place and what is wrong with
it. It is recalculated on saving and applies to the saved state.

| Rule | Level |
|---|---|
| Link text names a different address than the link target | look at it |
| Link via a short-link service or to a bare IP address | look at it |
| Sender address at a free provider (e.g. gmail.com, gmx.de) | look at it |
| Domain check of the chosen mail server has open points (reference, no second check) | note |
| Subject in capitals, several “!” or “?”, very long | note |
| Typical advertising words in the subject (short German list) | note |
| Almost only images, images without description | note |
| Links without encryption (`http://`) | note |
| HTML over 102 KB (Gmail clips it, the unsubscribe link can disappear) | note |

Links are only read, **never opened or looked up**.

**Honest limit:** whether a mail lands in the spam folder is decided by each provider itself, mainly based on the reputation
of the sender address. These rules find gross mistakes; no delivery is promised by them. The box says so
too.

### Why no ready-made spam filter (variant for question 1)

An own `rspamd` container could additionally deliver a score. Against it:

- In the default setting it queries external services: comparison lists of rspamd.com (“fuzzy”, which sends
  checksums of content out) and block lists for links via DNS. Both would have to be switched off and checked on every
  update.
- Without these lists and without training the score says little; many rules assess the path of the mail, which does not
  exist yet before sending (e.g. the signature is still missing).
- The explanations are English and technical; they would have to be translated for the UI.
- One more service in operation (Compose and Swarm).

SpamAssassin would have the same disadvantages. Sources: <https://docs.rspamd.com/modules/fuzzy_check/>,
<https://docs.rspamd.com/modules/rbl/>.

*Check here:* Notes without a score, approval remains possible (questions 1 and 2).

![Spam assessment with notes, desktop](../bilder/zustellbarkeit-konzept/05-entwurf-hinweise-rechner.png)

![Spam assessment with notes, phone](../bilder/zustellbarkeit-konzept/05-entwurf-hinweise-handy.png)

*Check here:* The unremarkable case.

![Unremarkable, desktop](../bilder/zustellbarkeit-konzept/06-entwurf-unauffaellig-rechner.png)

![Unremarkable, phone](../bilder/zustellbarkeit-konzept/06-entwurf-unauffaellig-handy.png)

*Check here:* Being checked, not yet saved, failed.

![Further states at the draft, desktop](../bilder/zustellbarkeit-konzept/07-entwurf-zustaende-rechner.png)

![Further states at the draft, phone](../bilder/zustellbarkeit-konzept/07-entwurf-zustaende-handy.png)

*Check here:* The variant for question 1 with a score (not recommended).

![Variant with score, desktop](../bilder/zustellbarkeit-konzept/08-entwurf-variante-punkte-rechner.png)

![Variant with score, phone](../bilder/zustellbarkeit-konzept/08-entwurf-variante-punkte-handy.png)

## 5. Together with the delivery analysis

- **One menu item “Zustellung”** (right `versand.lesen`). At the top per mail server “preventive”, below “what has
  arrived”. If everything is in order, a card is only a few lines high.
- “Jetzt prüfen” needs `mailserver.verwalten`.
- The explanation box “Absender-Domain vorbereiten” on the page “Mailserver” **moves**. Only the
  state in one word and the reference remain there. So the check is in exactly one place.
- The retrieval (IMAP, with POP3 as fallback) is built only once, by the delivery analysis. Its rule “load delivery reports only” is extended by
  our own check mail.
- The test mail buttons stay as they are.

*Check here:* On “Mailserver” only the state and the reference remain.

![Page “Mailserver” with reference, desktop](../bilder/zustellbarkeit-konzept/09-mailserver-verweis-rechner.png)

![Page “Mailserver” with reference, phone](../bilder/zustellbarkeit-konzept/09-mailserver-verweis-handy.png)

## 6. Technology

- **New in the code (English):** `src/deliverability.rs` (domain check, check mail), `src/spam_check.rs` (rules as a
  pure function over subject, text, HTML, sender). Block lists and reverse resolution are simple DNS queries in
  `src/deliverability.rs`; DNS, DKIM and DMARC with the library `mail-auth`
  (Apache-2.0 or MIT).
- **Data:** one table `mail_server_checks` (mail server, time, result, identifier of the check mail), deleted with
  the mail server. Additions only, the previous image keeps running. The spam assessment is not stored.
- **For assistants (MCP):** new tools `check_mail_server` and `check_draft`; `test_mail_senden` names the
  notes too. The assistant triggers a check mail only with explicit confirmation.
- **What leaves the server:** DNS requests about the sender domain and the sending address (so the
  block list operators learn this address), and the check mail to our own mailbox. No content to external services.
- **Tests:** one example per rule; E2E with Mailpit and a small test name server (configurable only in the test build),
  including missing records, duplicate SPF record, wrong signature, timeout,
  foreign customer, missing right, reverse resolution
  without a matching way back, listed address, error answer `127.255.255.254`, failed counter-check; browser test light and dark.

## 7. Size and order

Estimate; lines including tests.

| Package | Content | Size | Effort (agent) | Requires |
|---|---|---|---|---|
| **A. Domain check** | cards on “Zustellung”, move the box, daily check, “Noch offen”, MCP | **M**, approx. 800 lines | 1 task, 3–4 h | page “Zustellung” (package 1 from FBE7AD78) |
| **B. Spam assessment** | rules, box at the draft, MCP | **M**, approx. 600 lines | 1 task, 3 h | nothing |
| **C. Check mail** | send, fetch, recalculate signature, read sending address, reverse resolution, block lists with counter-check, E2E | **M–L**, approx. 950 lines | 1 task, 4–5 h | A and retrieval (package 2a from FBE7AD78) |
| only with variant 4b | field for the Spamhaus key on “Server” | **S**, approx. 150 lines | 1 h | C |
| only with the variant in question 1 | `rspamd` in Compose and Swarm, isolated | **M**, approx. 500 lines | 1 task, 4 h | B |

A to C together: **approx. 2,350 lines**, three tasks. Until C, signature, reverse resolution and block lists are
at “nicht geprüft”, and the card shows at most “Teilweise geprüft”.

## 8. Questions for Lino

1. **Spam assessment:** are traffic light and notes from own rules enough (recommendation), or should a
   score from an own spam filter service be added (picture “Variante”)?
2. **Approval:** only warn (recommendation), or ask once more before approval on “Bitte ansehen”?
3. **Check mail:** may “Jetzt prüfen”, after a confirmation prompt, send a mail to our own sender address
   (recommendation)? Without it, signature, reverse resolution and block lists stay unchecked.
4. **Block lists:** which lists should be asked? Only the address of the outgoing server goes to the operator,
   no content.

   | | What | For | Against | Effort |
   |---|---|---|---|---|
   | **4a (recommendation)** | SpamCop only | Warns early of rejections, no account, no key | Only one, aggressive list; Spamhaus is missing | included in C |
   | 4b | SpamCop and Spamhaus with own key | Covers a further widely used list | Clarify with Spamhaus beforehand whether it is free for a business, otherwise subscription | C and approx. 150 lines |
   | 4c | None | No third party learns the address | A block is only noticed by bounces; the row is dropped and “Alles in Ordnung” names only the remaining points | approx. 150 lines less |

5. **Order:** first B, because it requires nothing, then A and C together with the delivery analysis
   (recommendation)?
