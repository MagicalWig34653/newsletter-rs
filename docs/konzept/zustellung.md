# Delivery: what arrived and why the rest did not

As of 20.12.2026 (after the acceptance review), card FBE7AD78. Common page with the deliverability check (card B4361309).
Example values under `example.test`.
**As of 23.12.2026 (card A4F0A6C5):** from section 3 the reading via IMAP is built; the bounces are in the
report of the send under „Nicht zustellbar“. Not built: POP3, the probe bounces, the figure „nicht zuordenbar“
and the page „Zustellung“.

## 1. What the program knows today

- Per recipient and send there is one row in `deliveries`: `pending`, `sending`, `sent`, `failed`, `skipped`,
  plus the error text `last_error`.
- **`sent` only means: our own outgoing server accepted the mail.** Whether the recipient's mailbox takes it
  is decided afterwards.
- If the outgoing server rejects immediately (5xx) or is unreachable after all attempts, it says `failed`.
  `versand::grund_einfach` already translates the text into a sentence in everyday language; send page, feedback mail,
  single view and assistant use it.
- Many refusals („mailbox does not exist“, „full“, „rejected as spam“) presumably only arrive **later as a mail of their own**
  (bounce; assumption, the share depends on the outgoing server and is clarified before package 2a) in the mailbox of the sender address. Nobody reads it today. Nevertheless the UI says
  „zugestellt“ and „Zustellquote“.

So the card's question can only be answered if the program reads the bounces.

## 2. The page „Zustellung“

New entry under „Newsletter“ after „Versände“, right `versand.lesen`, filtered by the person's newsletters.

*Check here:* figure, reasons and per reason a „Was tun?“. The box at the top is only the place for the
deliverability check. Example values; the images are drafts.

![Page „Zustellung“ after a send, desktop](../bilder/zustellung-konzept/01-zustellung-desktop.png)

![Page „Zustellung“ after a send, phone](../bilder/zustellung-konzept/01-zustellung-phone.png)

*Check here:* the other states: no send yet, retrieval not set up, probe running, retrieval disrupted.
Already known rejections stay visible in each of these states with „Warum nicht?“.

![States of the page „Zustellung“, desktop](../bilder/zustellung-konzept/02-zustaende-desktop.png)

![States of the page „Zustellung“, phone](../bilder/zustellung-konzept/02-zustaende-phone.png)

While the page loads, placeholders are shown as everywhere in the administration. Without the right `versand.lesen` the
menu item is missing; without `mailserver.verwalten` „Bitte die Betreuung informieren“ is shown instead of the button.

### Reasons and what to do

Under each reason there are a sentence „Was tun?“ and the addresses. A reason without hits does not appear.

| Reason on the page | When | Was tun? |
|---|---|---|
| Postfach gibt es nicht | status `5.1.1`, „user unknown“, „no such user“ and the like | The person signs up again on the website with the right address. The address cannot be changed by hand. |
| Adresse falsch geschrieben | already detected before sending | as „Postfach gibt es nicht“ |
| Domain unbekannt | `5.1.2`, `5.4.4`, „domain not found“ | as „Postfach gibt es nicht“ |
| Postfach ist voll | `5.2.2`, „mailbox full“ | Nothing. The next newsletter tries again. |
| Als Spam abgelehnt | **only** if the mail server's answer explicitly names spam | Inform the technical support; look at the domain check above. |
| Nur vorübergehend abgelehnt | 4xx several times | Nothing. The next newsletter tries again. |
| Abgelehnt, Grund nicht erkannt | every other permanent rejection | For individual addresses nothing. For many, inform the technical support. |
| Fehler auf unserer Seite | outgoing server unreachable or mail cannot be created | Inform the technical support; it is not the addresses. |
| Unklar | „Versand unterbrochen“, unintelligible answer | Do not send again. If the mail is important, ask the person. |

**Order:** spam explicitly named is checked first. „Mailbox unavailable“ and „recipient address
rejected“ (today „Postfach gibt es nicht“) only count that way if status `5.1.x` is there; otherwise „Grund nicht
erkannt“. If a bounce reports `failed` with status `4.x.x` (e.g. delivery period expired), that is „Nur
vorübergehend abgelehnt“. One test per case.

**No reason is guessed.** Today's catch-all sentence in `grund_einfach` („zum Beispiel als unerwünscht eingestuft“)
loses the addition in brackets and becomes „Abgelehnt, Grund nicht erkannt“. „Spam“ appears only where the mail server
says it (test: an unrecognised rejection must never land in the spam group).

- Every delivery counts **exactly once**: without error message, not arrived (by reason), unclear, skipped,
  still open. **Unclear** are „Versand unterbrochen“ and „unverständlich geantwortet“: there nobody knows whether the mail
  went out.
- There is never proof that a mail arrived. That is why it says „ohne Fehlermeldung“, with the sentence
  „Rückläufer kommen meist in wenigen Minuten, manchmal erst nach Tagen.“
- „Ohne Fehlermeldung“ only appears if all three hold: the deliveries carry an identifier, retrieval has been running since
  the send without errors, and the **probe** (section 3) or a real send has once found a bounce in this mailbox. Otherwise it says
  „196 an den Postausgang übergeben“ and below it what is missing. „Set up“ alone is not enough, because bounces
  can also land in another mailbox.
- The classification stays in `grund_einfach`; the function additionally delivers heading and „Was tun?“ per reason
  and gets the one new distinction „spam explicitly named“. No second classification. For this its classification by status code and diagnosis is extracted: today
  it only recognises texts with the sending program's prefix; a bare bounce text („550 5.1.1 …“) would give
  „Die Mail ließ sich nicht erstellen“. Both sources use the same mapping, with a test per example.
- The list „Nicht zustellbar“ moves from the send page to here. The send page keeps the figures and links.
- The same figures everywhere: overview (rate, warning), send list (`zaehlung`), report (also for the
  assistant), recipient filter „unzustellbar“ and single view. „Zugestellt“ becomes „übergeben“ or
  „ohne Fehlermeldung“.
- The feedback mail goes out as today once directly after the send. It then says „übergeben“ and that
  bounces appear on the page „Zustellung“. No second mail.

**No open or click tracking.** Only error messages from mail servers are evaluated.

## 3. Reading bounces

**Retrieval first via IMAP, POP3 only as fallback** (Lino 3.12. on the sending mailbox: „bevorzugt IMAP, POP3 als
Rückfall“, i.e. IMAP preferred, POP3 as fallback). Can be switched on or off per mail server (page „Mailserver“, right `mailserver.verwalten`): type of retrieval
(„IMAP“ preselected, „POP3, falls Ihr Anbieter kein IMAP hat“), host, port, TLS type, user, password (suggestion:
as for sending). TLS types as for sending; „ohne Verschlüsselung“ only where it is also allowed for SMTP.
The program never changes the method by itself.

- **IMAP** reads the inbox and the spam folder (bounces like to land there; found through the IMAP marking
  `\Junk` according to RFC 6154, otherwise by usual names; if none is found, „Verbindung testen“ says so), with a ready library
  (e.g. `async-imap`) and TLS via `tokio-rustls`, which is already in the dependency tree.
- **POP3** only sees the inbox. That is stated with the selection.

*Check here:* the setup on „Mailserver“, IMAP preselected.

![Fetching bounces on „Mailserver“, desktop](../bilder/zustellung-konzept/03-abruf-desktop.png)

![Fetching bounces on „Mailserver“, phone](../bilder/zustellung-konzept/03-abruf-phone.png)

- *Built:* on saving the program checks the login to the mailbox; there is no second check button.
- Password encrypted like the SMTP password, also in `schluessel_wechseln`. If the target changes, it is
  discarded as with the SMTP password: an inherited password never goes to a newly entered host.
- Target checked as when sending (`ziel_aufloesen`), connection to the checked IP with the name in TLS. Time limits
  and maximums for line length, response size and messages per run (also on the first run over a full
  mailbox).
- **Login to the mailbox** is checked by the existing button „Verbindung testen“ (`verbindungstest.md`) as a further
  step, without a mail. No second check button for it.
- **Probe** (button „Probe-Rückläufer senden“): sends a mail to a non-existent address
  (`…@<random>.invalid`). Only when its bounce arrives in the mailbox does retrieval count as covered. Many
  outgoing servers reject `.invalid` immediately; then a second probe goes to a random address of one's own
  sender domain. If it brings no bounce either (e.g. because the domain accepts everything), it stays „übergeben“
  until the first real bounce is matched; that counts just as well as proof.
- **State of the probe**, on „Mailserver“ and below the figure on „Zustellung“: „Abruf wird geprüft, das kann einige
  Minuten dauern.“ After 30 minutes without a bounce: „Die Probe kam nicht zurück. Landen Rückläufer in diesem
  Postfach? Bitte Postfach und Absenderadresse prüfen.“
- **Shared mail server:** bounces go to the sender address, and it can be a different one per customer. The
  probe therefore runs per sender address; whoever's bounce does not arrive in the retrieved mailbox sees „übergeben“.
- Not part of this: providers that require an OAuth login (e.g. Microsoft 365). App passwords work.

- **Read only.** Never delete, never move, never mark as read (IMAP: `EXAMINE` and `BODY.PEEK`, POP3:
  no `DELE`). The program remembers what it has already seen (IMAP: per folder `UIDVALIDITY` and last `UID`; POP3:
  `UIDL`).
- First only the headers (IMAP: `BODY.PEEK[HEADER]`, POP3: `TOP`). Only a delivery report is loaded (up to 1 MB, larger ones evaluated truncated)
  (`multipart/report; report-type=delivery-status`, RFC 3464). Other post in the same mailbox is neither
  stored nor logged.
- **Matching:** every delivery gets a random identifier as `Message-ID` and additionally as a header of its own
  (in case the outgoing server replaces the `Message-ID`). The bounce contains the headers of the original mail. Only a
  hit on this identifier, and only for a send that ran through this mail server, changes anything. Forged bounces
  without an identifier thus have no effect. The identifier is stored **before** sending (in the same step as
  `sending`) and stays the same on retries. `Message-ID` is blocked in `mailer::build`, it needs an
  own field in `Mail`.
- Only `Action: failed` counts. „Delayed“ and out-of-office notes are skipped.
- Reports without an identifier (the original headers are optional according to RFC 6522) or in free text appear as
  the figure „nicht zuordenbar“, without content. Because this figure arises per mailbox (also for test, confirmation and
  welcome mails or a mailbox of several customers) and cannot be filtered by newsletter, it is only
  on the page „Mailserver“.
- Retrieval every 5 minutes in a background run of its own with its own database lock, so that a hanging mailbox
  does not slow down sending.

**Data** (additions only, the previous image keeps running): `deliveries.tracking_id`, `bounced_at`,
`bounce_detail` (status code and diagnosis, at most 500 characters); a table of what has been seen per mail server;
the retrieval fields on `mailserver`. New columns may be empty (`NULL`), the new table
is deleted with the mail server (`ON DELETE CASCADE`), otherwise the previous image could no longer delete a mail server. The values of `deliveries.status` stay as they are: „not arrived“ is
`failed` (except „unclear“) **or** `bounced_at` set. To be adapted are `zaehlung`, `report`, `UNZUSTELLBAR`,
delivery and unsubscribe rate, the person's history, the MCP texts, README and `verwaltung.md` including PDF. The
volume limits stay right because `status` remains unchanged.

The person's status does not change by itself (no automatic „bereinigt“). They appear as today as
„unzustellbar“.

**This changes an earlier decision:** `mandanten.md` and `mehrfach-newsletter.md` list bounces as
„not part of this“. Without them the page does not answer the card's question.

**Not part of this:** webhooks of sending services, spam complaints (feedback loops), evaluation of the
confirmation and welcome mails, bounces for sends before the installation (they lack the identifier).

## 4. Deliverability check (B4361309) on the same page

The page has two parts: **preventive** „Kommt unsere Post gut an?“ (per mail server, top) and **retrospective** „what
arrived“ (this concept). Content, images and size of the first part are in `zustellbarkeit.md`; its
check mail uses the retrieval from section 3 and extends its rule „load only delivery reports“ by this one mail.
No second menu item, the same words.

## 5. Size and build packages

Estimate; lines including tests.

| Package | Content | Size | Effort (agent) |
|---|---|---|---|
| **1. Page and honest figures** | page „Zustellung“ from the existing data, reasons grouped, „übergeben“ instead of „zugestellt“ everywhere, light/dark, 390 px | **M**, approx. 600 lines | 1 assignment, 3–4 h |
| **2a. Retrieval (IMAP)** | setting, IMAP retrieval, probe, migration, rights, E2E with Mailpit and IMAP mock | **M–L**, approx. 1,100 lines | 1 assignment, 4–5 h |
| **2b. Matching** | parse delivery reports (new library for e-mails), identifier per delivery, extend figures and „unzustellbar“, E2E | **M–L**, approx. 1,000 lines | 1 assignment, 4–5 h |
| **2c. POP3 fallback** | POP3 as second choice, E2E against Mailpit | **S**, approx. 300 lines | 1 assignment, 1–2 h |
| **3. Deliverability check** | B4361309, see `zustellbarkeit.md`; the spam assessment is already built | two packages, each M | two assignments |

Order 1 → 2a → 2b → 2c → 3, one after another: all touch `versand.rs` or `verwaltung.rs`.
Package 1 does not yet show „Abruf einrichten“ and the pointer to the domain check; both come with 2a and 3.
Package 1 alone answers the question only in part; the card is only done with package 2b.

**Before** package 2a clarify (Brain with operations): whether the outgoing server in use sends bounces to the sender
address, offers IMAP without OAuth and includes the original headers. Confirm the probe to `.invalid` on the real
outgoing server.

**Tests:** Mailpit cannot do IMAP. Because tests only use mocks or Mailpit, IMAP gets a small
server mock in the E2E tests (login, folders, reading); POP3 is tested for real against Mailpit. Reproduced
delivery reports, plus cases with a wrong identifier, another customer, „delayed“ and a broken structure. The mock
does not prove that a real provider answers the same way; only the probe on the real mailbox shows that.
