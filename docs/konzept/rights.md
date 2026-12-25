# Concept: rights per customer

Card 7425E3BB (managing people, customers and rights together). As of 19.12.2026. **Concept only, building happens
after your yes.** All pictures show invented example data.

Builds on the concept “Kunden und Personen” (`lifecycle.md`, cards 8466046A, 2599BBF6, A47DE3A2). Assigning, moving,
removing, locking and creating a person, resetting access and deleting customers are **only in that one** and are
not proposed again here.

## In short

- **Roles instead of single checkboxes:** per customer you give a person a role: Verwaltung, Redaktion, Adresspflege,
  Nur ansehen. Own roles remain possible.
- **Everything on the person's page:** per customer the role and, in words, what it allows.
- **Safer:** nobody grants more than they are allowed themselves, and in the chat never more is possible than in the
  UI.

## Questions (pictures for them further down)

1. **Rename “Gruppen” to “Rollen”**, with the four ready-made roles? Recommendation: yes. (Picture “Reiter Rollen”.)
2. Should **Redaktion** be allowed to **approve** (send) newsletters itself? Recommendation: no, Verwaltung does that. For
   this the **chat** has to change too: today the one chat checkbox “schreiben” there also allows sending.
   (Section 6.)
3. **Nobody grants or changes more than they are allowed themselves?** Recommendation: yes. (Picture “Niemand vergibt mehr”.)
4. Should it be possible to give **“Alle Kunden verwalten” to a second person in the UI** and take it away? Recommendation: yes,
   with confirmation; the last such person stays.
5. Change roles **in the assistant** too? Recommendation: yes, with the same code by e-mail as for deleting
   (question 5 in the other concept). “Alle Kunden verwalten” never in the assistant.
6. May the **Verwaltung of a customer** **remove** people **at their customer themselves**? Recommendation: yes. (In the
   other concept only someone who manages all customers can do this so far.)

## What exists today

| Topic | Today | Missing |
|---|---|---|
| Rights per customer | yes, groups belong to a customer | you cannot see per person what they may do where |
| Rights per newsletter | yes, on the group | – (stays that way) |
| Ready-made roles | “Verwaltung”, “Adresspflege” | “Redaktion”, “Nur ansehen” |
| Rename, delete group | – | both |
| Limit when granting | – | whoever manages people can grant any group, also to themselves |
| Manage all customers | only the person set up on the server | not visible in the UI and cannot be granted |
| Confirm with passkey or password | groups, people, mail server | page “Server”, create and rename customer (043A3814) |

## Who may do what

| | Employee | Verwaltung of a customer | Manage all customers |
|---|---|---|---|
| Sees | only their customers, depending on role | everything at their customer | all customers |
| Creates people (with at least one role) | no | yes, at their customer | yes, everywhere |
| Gives and takes roles | no | up to their own rights | all |
| Changes, locks, resets or removes people who may do more | no | no | yes |
| Removes a person at this customer (question 6) | no | yes, if the person may not do more | yes |
| Adds an existing person to another customer or moves them | no | no | yes |
| Creates customers, deletes them, changes server settings | no | no | yes |

The last two rows already apply today or come from the other concept. “Verwaltung of a customer” means: any person
with the right “Personen anlegen”; if they have fewer rights than the role “Verwaltung”, theirs apply.

## The four ready-made roles

| Right | Verwaltung | Redaktion | Adresspflege | Nur ansehen |
|---|---|---|---|---|
| View recipients and overview | yes | yes | yes | yes |
| Add recipients | yes | – | yes | – |
| Change a recipient's address | yes | – | yes | – |
| Unsubscribe recipients | yes | – | yes | – |
| Download recipient list | yes | – | – | – |
| Import addresses from Mailchimp | yes | – | – | – |
| View newsletters and reports | yes | yes | – | yes |
| Write newsletters and send test mails | yes | yes | – | – |
| Approve (send), pause, resume | yes | – (question 2) | – | – |
| Change a newsletter's name | yes | yes | yes | – |
| Change a newsletter's identifier | yes | – | – | – |
| Ask questions in the chat | yes | yes | – | yes |
| Work in the chat, as far as the other rights allow | yes | yes | – | – |
| Create and lock people, give roles | yes | – | – | – |
| Create and change roles | yes | – | – | – |
| Set up mail server and sender | yes | – | – | – |
| View settings | yes | – | – | – |
| Change colour, texts of the signup page, website connection | yes | – | – | – |

“Verwaltung” and “Adresspflege” already exist, their rights stay exactly as they are. “Redaktion” and “Nur ansehen” are
new. All four apply to all newsletters. “Adresspflege” may change newsletter names, on the page “Newsletter” (since
22.12.) and in the chat.

## 1. Role per customer, visible

![List, desktop](../bilder/rights-concept/01-users-rechner.png)
![List, phone](../bilder/rights-concept/01-users-handy.png)
![Page per person, desktop](../bilder/rights-concept/02-person-rechner.png)
![Page per person, phone](../bilder/rights-concept/02-person-handy.png)

Instead of the two sections “Gruppen” and “Kunden”, the page per person from the other concept gets **one card per
customer**. Whoever manages only one customer sees only that customer's card, with “Rollen ändern” and “Entfernen” (section 3). “Benutzer” becomes **“Personen”** everywhere, as in the heading of the page (also the button “Person anlegen”,
in the other concept still “Benutzer anlegen”).

**Which newsletters** a role applies to belongs to the role, not to the person; the card says so. Whoever wants to give
someone only one newsletter creates an own role for that (in the example “Ansehen Vereinsnachrichten”).

![Choose roles, desktop](../bilder/rights-concept/03-role-picker-rechner.png)
![Choose roles, phone](../bilder/rights-concept/03-role-picker-handy.png)
![Saved, desktop](../bilder/rights-concept/04-saved-rechner.png)
![Saved, phone](../bilder/rights-concept/04-saved-handy.png)
![Saving failed, desktop](../bilder/rights-concept/04b-save-failed-rechner.png)
![Saving failed, phone](../bilder/rights-concept/04b-save-failed-handy.png)

## 2. Managing roles

![Tab Rollen, desktop](../bilder/rights-concept/05-roles-rechner.png)
![Tab Rollen, phone](../bilder/rights-concept/05-roles-handy.png)
![Edit role, desktop](../bilder/rights-concept/06-role-editor-rechner.png)
![Edit role, phone](../bilder/rights-concept/06-role-editor-handy.png)
![Deleting not possible, desktop](../bilder/rights-concept/07-role-delete-blocked-rechner.png)
![Deleting not possible, phone](../bilder/rights-concept/07-role-delete-blocked-handy.png)

- “Redaktion” and “Nur ansehen” are added for all customers. Existing people keep exactly their rights.
- “Verwaltung” cannot be deleted.
- The selection “for which newsletters” stays in the role, as in the group today.
- When creating a person (other concept) the field is then called “Rollen” instead of “Gruppen”.

## 3. Limits when granting, changing and removing

![Nobody grants more, desktop](../bilder/rights-concept/08-limited-rechner.png)
![Nobody grants more, phone](../bilder/rights-concept/08-limited-handy.png)

Applies when creating, when giving and taking away roles, when editing and deleting a role, also for the
newsletter selection and in the assistant.

![Person may do more, desktop](../bilder/rights-concept/17-more-rights-rechner.png)
![Person may do more, phone](../bilder/rights-concept/17-more-rights-handy.png)

Whoever may do **less** than a person cannot change anything about them: not take a role, not remove, not lock,
not reset.

![View of a customer's Verwaltung, desktop](../bilder/rights-concept/15-own-customer-rechner.png)
![View of a customer's Verwaltung, phone](../bilder/rights-concept/15-own-customer-handy.png)
![Remove, desktop](../bilder/rights-concept/16-remove-confirm-rechner.png)
![Remove, phone](../bilder/rights-concept/16-remove-confirm-handy.png)

- **Removing** is a button of its own (question 6). Today it happens hidden: all checkboxes off, and for people with
  further customers the assignment ends. If it is the only customer, access is locked, as in the other concept. The
  Verwaltung learns nothing about the person's other customers in the process.
- **Without a role** you can no longer save. Whoever already has none today stays visible with “keine Rolle”, sees
  nothing and is asked to contact the Verwaltung (picture “Ohne Rolle”).
- Locking and resetting people with several customers remain reserved, as today, for whoever manages all.

## 4. Managing all customers

![Give, desktop](../bilder/rights-concept/09-all-customers-rechner.png)
![Give, phone](../bilder/rights-concept/09-all-customers-handy.png)
![Right present, desktop](../bilder/rights-concept/09b-has-all-rechner.png)
![Right present, phone](../bilder/rights-concept/09b-has-all-handy.png)
![Take away, desktop](../bilder/rights-concept/09c-take-confirm-rechner.png)
![Take away, phone](../bilder/rights-concept/09c-take-confirm-handy.png)
![Last person, desktop](../bilder/rights-concept/10-last-one-rechner.png)
![Last person, phone](../bilder/rights-concept/10-last-one-handy.png)

The new person gets a notification mail. Whoever has only a password without a second factor has to set that up first
(this rule already exists).

## 5. One way to confirm (043A3814)

![Server, desktop](../bilder/rights-concept/11-confirm-server-rechner.png)
![Server, phone](../bilder/rights-concept/11-confirm-server-handy.png)

The page “Server” as well as “Kunde anlegen” and “umbenennen” use the same window as all other sensitive
changes; the server page's own confirmation field is dropped. The same applies to decommissioning, deleting,
moving and removing from the other concept. The second part of card 043A3814 (newsletter selection of a
group with confirmation, everything in one step) is already built.

## 6. In the chat never more than in the UI

Today, when sending, the assistant checks only the chat checkbox “Newsletter schreiben, testen, freigeben und anhalten”,
not the right to approve. A “Redaktion” could therefore either not write in the chat at all or also send
there. Proposal: every action in the chat needs **both**, the chat checkbox **and** the right that the same action
needs in the UI (sending and pausing: “freigeben”; Mailchimp: “übernehmen”; writing: “schreiben”).

- “Verwaltung” notices nothing of this.
- **Consequence:** whoever has an own group with the chat checkbox but without “freigeben” can no longer
  send in the chat afterwards. The chat checkbox is then only called “Im Chat arbeiten, soweit die anderen Häkchen es erlauben”.

## Errors, loading, without a role

![Loading, desktop](../bilder/rights-concept/12-loading-rechner.png)
![Loading, phone](../bilder/rights-concept/12-loading-handy.png)
![Load error, desktop](../bilder/rights-concept/13-load-error-rechner.png)
![Load error, phone](../bilder/rights-concept/13-load-error-handy.png)
![Without a role, desktop](../bilder/rights-concept/14-no-role-rechner.png)
![Without a role, phone](../bilder/rights-concept/14-no-role-handy.png)

Without the necessary right: “Nicht freigegeben” as today. Every change is recorded in the log.

## Not recommended

- **One large checkbox table** (people times rights): not readable on the phone, and every person becomes a special case.
- **Fixed roles without own ones:** simpler, but the selection per newsletter and special cases would be lost.
- **Rights directly on the person** in addition to roles: a second way for the same thing.

![Checkbox table, desktop](../bilder/rights-concept/v1-matrix-rechner.png)
![Checkbox table, phone](../bilder/rights-concept/v1-matrix-handy.png)

## Size and order

Estimate for the build by agents, each with tests (red first), E2E, pictures and cross-reading:

| Part | Size | Time | What is in it |
|---|---|---|---|
| Role per customer visible | S | 2–3 h | “Darf / darf nicht” on the person's page and in the list |
| Managing roles | M | 3–4 h | renaming the labels, two new templates, rename and delete a role |
| Limits when granting and removing | M | 3–4 h | one central check, remove button, extend the matrix test |
| Chat follows the rights | S | 2–3 h | every tool additionally checks the right of the UI, rename checkbox, test per tool |
| Manage all customers | S | 2–3 h | give, take, last person, notification mail |
| One way to confirm | S | 1–2 h | server page and customers (043A3814) |
| Assistant | S | 2–3 h | view and change roles |
| **Total** | **L** | **15–22 h** | |

**Recommendation:** build it, **after** 8466046A (the page per person is the basis). The limit when granting, the chat and
the confirmation on the server page are independent of it and can come first.

## For the build

- No new rights system: roles are today's groups, the check stays `src/rechte.rs`. New names in the code
  in English.
- “Darf / darf nicht” is derived from the rights themselves, not from the description of the role.
- If a customer already has an own group “Redaktion” or “Nur ansehen”, it stays unchanged.
- No way around the server: the server checks the limit, the greyed-out field is only the display.
