# Customers become newsletters

<style>
  body { font-size: 8.7pt; line-height: 1.28; }
  h2 { margin: 2.8mm 0 1.2mm; }
  table { table-layout: auto; font-size: 8.2pt; margin: 1.5mm 0 3mm; }
  th, td { padding: 1.1mm 1.8mm; }
  p, ul { margin: 1.8mm 0; }
  pre { margin: 1.5mm 0; padding: 2mm 3mm; }
  .picture { break-before: page; margin: 0; }
  .picture img { max-height: 258mm; display: block; margin: 0 auto; }
</style>

Concept of 20.12.2026. None of it is built yet. All names and addresses in the images are invented.

**In short:** what is called „Kunde“ today is in future called **Newsletter**: a signup list with everything that belongs to it.
Newsletters can be put into **groups**. There are rights per newsletter or per group. Every newsletter has
its own address list, there is no common list. Links, website connection and data stay as they
are; no address is copied and no mail is sent.

## Your questions

Question 5 is answered, the others are open. An answer like this is enough: „all as recommended“ or „3 differently: …“.

| # | Question | Recommendation | Otherwise |
|---|---|---|---|
| 1 | Newsletter groups only on one level, a newsletter in at most one group? (figures 1, 2, 4) | **Yes.** Everyone sees at a glance who has access. | Nested or multiple: more flexible, but hardly comprehensible. |
| 2 | Rights as **roles**, defined once, granted per person for a newsletter or a group? (figure 3) | **Yes.** Replaces today's rights groups, which are maintained separately per customer. | Keep rights groups per newsletter: less rework, but every change several times. |
| 3 | The same address in two newsletters are two separate entries, unsubscribing applies only there? (figure 5) | **Yes.** The database is already built this way today. | A button „unsubscribe from all“: would need an overarching list after all. |
| 4 | Because of your answer to 5 nobody should be merely pre-registered: drop the announced mail and the 30-day period? | **Yes.** If the conversion finds someone after all, it aborts without changing anything. | As first intended: one mail with an invitation, delete after 30 days without signup. |
| 5 | Keep the old „Vormerken“ (pre-registration) running for a transition period? | **Answered: no, it was never in use.** It is dropped with the rework, without transition. | – |
| 6 | Moving recipients between newsletters stays, only for the operator, with a note on consent? (figure 6) | **Yes.** Needed for wrongly sorted imports. | Drop it: then only export and import, the proof is lost. |
| 7 | Deleting in two stages: „Stilllegen“ (reversible) and „Endgültig löschen“ with download beforehand, without a waiting period? (figure 7) | **Yes.** „Stilllegen“ is already the safety net. | With a 30-day period: safety net, but data stays longer than wanted. |
| 8 | Signup mails: permanently only one level per newsletter, without own texts per tag (and without pre-registration mail)? | **Yes.** Tags never trigger a mail. | Keep own texts per tag, as in the accepted mail concept. |
| 9 | Order: first the rework (steps 1 and 2), then the new pages (views, domains, storage limit)? | **Yes.** Otherwise the pages are built twice. | In parallel: visible sooner, more rework. |

## Addendum: your four wishes (20.12., 20:10)

This changes nothing about the open questions. It is already being built on today's state (card 2C527233), the rework takes it along.

| Wish | How the concept has it |
|---|---|
| Form without a tag | The tag per form is optional. Without a tag the form only signs up for the newsletter. |
| Through which form? | Every address has a **signup history**: per entry date, route (form with name, website connection, import, by hand), tag and whether a mail went out. A second form gives a second row. The name stays readable even if the form is deleted. If the information is missing for old entries, it says „Weg nicht bekannt“. |
| One confirmation per newsletter | **Tags never trigger a mail.** Whoever signs up again while the link is valid (7 days), also via another form, gets no second mail; the one click confirms everything. If the link has expired, a new signup sends a mail again, otherwise the person would never get in. |
| Notes | Per address and newsletter (the same address in two newsletters has separate notes), in the UI and via MCP. They move along when moving, are deleted when deleting and never appear in a mail. |

## Structure


```
Newsletter group           (optional; only governs order and access)
└─ Newsletter              (today: customer)
   ├─ Recipients (with signup history and notes), tags, address groups, import, export, unsubscriptions, blocks
   ├─ Drafts, sends, reports
   ├─ Forms, website key, signup page
   └─ Sender, mail server, address in e-mails, images, settings
```

**Data model.** Today's customer record *becomes* the newsletter: same name, same identifiers, same
keys. The second, inner list level (today exactly one list per customer) stays invisible and is only removed in a
later step. New are groups, roles, the signup history
(one entry per signup) and the notes; for the form the tag becomes optional. No group is created by itself.

| Belongs to the newsletter | Remark |
|---|---|
| Mail server, sender, reply address | own server (belongs to exactly one) or shared one with own sender |
| Domain or address in e-mails | a domain belongs to exactly one newsletter |
| Website key, SDK, forms, signup page, unsubscribe and confirmation links | everything stays valid |
| Drafts, sends, images and attachments | including storage limit; there are no templates today, none are added |
| Tags, address groups, views, legal notice, privacy policy, colour, texts, signup mails, test addresses, audit log | |

A **newsletter group** only has a name: no own settings, no common list, no send to
the whole group.

**The page „Newsletter“** replaces the page „Kunden“. Only the operator can create groups and put newsletters into them, because that
changes who sees addresses. The previous address groups on the recipients are called „Adressgruppe“ everywhere, so that
„Gruppe“ means only one thing.

## Rights

- **Access** = person + role + a newsletter *or* a group. The operator (superadmin) may always do everything.
- A group role applies to all newsletters in the group, also ones added later. If a newsletter is
  taken out, access ends immediately.
- Whoever may manage persons can grant access only there and only up to their own rights (as today).
- The roles in figure 3 are examples. What a role may do is listed at the role itself as a short list in the UI
  („Adresspflege: Empfänger ansehen, importieren, Tags setzen“; „Verwaltung: zusätzlich Einstellungen, Formulare und
  Personen“). Names and rights come from today's rights groups.
- All previous customer rights become newsletter rights. Identical rights groups of different customers become
  one role; differing ones keep their name with a suffix. A test compares per person before and after:
  **nobody gains or loses a right.**

## Address list and tags

Every newsletter keeps its whole list itself: import, export, tags, unsubscriptions, undeliverable and blocked
addresses (suppression list). There is no global list and no search across all newsletters. Consequence: an access or
deletion request by a person is checked per newsletter, and an undeliverable address in A is still unknown in B.

**Tags without their own confirmation.** Tags only filter who among the subscribers gets a mail:

| Who gets the tag (form, SDK) | What happens |
|---|---|
| Already subscribed | tag immediately, no mail |
| New or not yet confirmed | at most one confirmation for the newsletter (addendum); the tag is attached afterwards, proof as today |
| Unsubscribed | as today: confirm anew first |
| Undeliverable or blocked | nothing |
| A staff member sets the tag | only the tag, no mail |

Today's checkbox „Bestätigungsmail“ on tag, form and when assigning is dropped for tags; „with confirmation“ only exists
for the signup to the newsletter.

Note: whoever knows someone else's address can add a topic to it through the public form. They cannot
sign anyone up anew.

## Moving recipients

Replaces „Anderem Kunden zuweisen“; the rules stay: only the operator, checkbox on consent (not preselected,
figure 6 shows it ticked only for illustration; without the checkbox moving is not possible), for the same
address one entry (an unsubscription stays an unsubscription, both proofs stay), old links stay valid, for
a whole list type in the name. Drafts and other things can be moved along as today.

## Deleting a newsletter

Replaces the card „Delete customers“. **Stilllegen:** no signup, no send, all data stays, back at
any time. **Endgültig löschen:** operator only; first view the figures and download addresses including proofs,
type in the name, confirm with passkey or password. Deleted are addresses, consents, drafts,
sends, tags, forms, images, domains, website keys and the own mail server; for a shared one only the
sharing. An audit log entry without addresses stays. Running sends are paused beforehand. An old
unsubscribe link that still reaches the server shows: „Diese Liste gibt es nicht mehr, Sie bekommen keine Mails mehr.“

## Empty, locked, errors

- Without access a newsletter appears nowhere. Without any access it says: „Ihnen ist noch kein Newsletter freigegeben.“
- No newsletter yet: notice with the button „Neuer Newsletter“. Empty group: „Noch kein Newsletter in dieser Gruppe“.
- Deleting a group: the newsletters stay, the group accesses end; the confirmation prompt names the affected persons.
- Deactivated: stays in the list as „Stillgelegt“, the signup page accepts nothing and says so.
- Moving and deleting succeed entirely or not at all; on an error everything stays as it was, with a message.

## Converting existing data

Every customer becomes one newsletter, one to one. **This is an assumption, not checked against the live data** (not even
for the Kubus instance; the concept does not touch live systems). Therefore the conversion checks itself beforehand: every customer
has exactly one inner list, and nobody is merely pre-registered (the Kubus prospect list of 18.12. is the example
where pre-registered people could arise). The check changes nothing and delivers a report with figures per customer, which
you see first on update. If it finds something, **the conversion aborts, the instance stays on the old state and
keeps running normally**; the report names what has to be settled first (e.g. merge two inner lists of a customer
or confirm or delete the pre-registered). Only then is it restarted. The dry run is the first
task of step 2. It is built in steps, each runnable on its own: first add new
tables and fields, remove old ones only at the very end.

| # | Content (size) | Way back to the old version |
|---|---|---|
| 1 | Word „Newsletter“ in UI and MCP, switcher, page „Newsletter“, groups (medium) | without loss; the old version does not know the groups |
| 2 | Roles and access (large) | rights as on the day of conversion; anything granted later is missing until converted again |
| 3 | Deactivating and deleting (medium) | possible; deleted things only come back from the backup |
| 4 | Tags without their own confirmation (medium) | possible |
| 5 | Cleanup: remove inner list and pre-registration, database names in English (medium) | only from the backup; only after longer operation |

**Vormerken** (pre-registration) was never in use and is dropped with the rework, including its own mail. The conversion first checks that
nobody is merely pre-registered; otherwise it aborts without changing anything (question 4).

## Via MCP (assistant)

Everything the UI can do, the assistant can do too, with the same limits: it never has more rights than the account
it works with. A function exists only once, the UI and the assistant use the same place in the program.

| Function | Via MCP | Limit |
|---|---|---|
| Create, rename groups, put newsletters in or take them out, delete group | yes (`newsletter_groups`, `newsletter_group_save`, `newsletter_group_assign`, `newsletter_group_delete`; already built) | operator only; deleting the group first shows the affected persons |
| Grant and revoke roles (person + role + newsletter or group) | yes (step 2) | only up to one's own rights, as in the UI |
| Move recipients | yes (step 3) | operator only; consent must be confirmed explicitly, there is no preset |
| Deactivate and reactivate | yes (step 3) | as in the UI |
| Delete for good | yes (step 3), but in two stages: first retrieve the figures and the address download, then delete with the typed name of the newsletter | operator only; an assistant without operator right is rejected; instead of a passkey the typed name counts (whoever wants it stricter can block deletion for the assistant altogether) |

## Website connection (SDK) and MCP

- Website keys, form numbers and all public links stay. No website has to change immediately.
- The parameter `newsletter:` in the SDK is still accepted. `preregister` is dropped (your answer to question 5).
- MCP: `newsletter` in future means the whole unit. `kunde`/`customer` and the old tool names
  (`kunden`, `customer_*`) remain as aliases for one version. `newsletter_liste`, which today lists
  sends, is then called `campaign_list`.
- The administration addresses `/verwaltung/kunden…` are renewed together with the change of the paths to English.

## State of „Anmelde-Mails“

You accepted the concept for the mail templates at 20:28. It is built separately: per newsletter and tag, without
customer level, without pre-registration mail. Whether the texts per tag stay permanently is still open (question 8).

**Needed regardless of your answer:** tags as a filter (already in progress); deleting all data of a newsletter, with a test.

<p class="picture"><img src="../../target/concept-images/newsletter-list/1-switcher.png" alt="Figure 1: switcher"></p>

<p class="picture"><img src="../../target/concept-images/newsletter-list/2-newsletters.png" alt="Figure 2: page Newsletter"></p>

<p class="picture"><img src="../../target/concept-images/newsletter-list/3-access.png" alt="Figure 3: access of a person"></p>

<p class="picture"><img src="../../target/concept-images/newsletter-list/4-group-confirm.png" alt="Figure 4: putting a newsletter into a group"></p>

<p class="picture"><img src="../../target/concept-images/newsletter-list/5-recipients.png" alt="Figure 5: address list"></p>

<p class="picture"><img src="../../target/concept-images/newsletter-list/6-move.png" alt="Figure 6: moving recipients"></p>

<p class="picture"><img src="../../target/concept-images/newsletter-list/7-delete.png" alt="Figure 7: deleting a newsletter"></p>
