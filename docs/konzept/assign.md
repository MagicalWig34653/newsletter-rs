# Assign to another customer (internal build concept)

Card 8466046A, as of 19.12.2026. Internal: no approval by Lino, built directly after the acceptance review
(Lino 19.12.). All decisions are made. Images: drafts with invented example data.

## One way in the UI

1. On the object **„Anderem Kunden zuweisen“** (recipients: tick them, several are possible).
2. Choose the target customer (deactivated customers are not offered; assigning out of them is allowed).
3. Preview: **Das geht mit**, **Das ändert sich**, **Schon vorhanden**, or **Geht gerade nicht** with the reason and the
   next step.
4. **Zuweisen.** If anything has changed since the preview, nothing happens and the new preview appears.

One dialog for all object types, no separate page „Zuweisen“, no second button „verschieben“ (today's
draft in `k-8466046a-kunden` is called „Verschieben“ and „Zugang geben“; both are replaced).

**Words in the UI:** **Person** (Lino's „Benutzer“, menu „Personen & Rechte“); a person **belongs to**
a customer; **Anmeldung** means password and passkeys; **Vorschau** is the list before assigning („Übersicht“
is only the menu item).

**Who may do it:** only whoever administers all customers (`superadmin`); otherwise the button is missing and server and MCP answer 403.
**How:** one transaction, all or nothing. **Audit log:** one `audit_log` entry each at the old
(`assigned_out`) and at the new customer (`assigned_in`): who, when, UI or
assistant, and in `details`: object type, IDs and names of the affected objects (for recipients only IDs), the other
customer, merged IDs, dropped groups and settings.

There is no **back** in the form of an „Rückgängig“ button; you assign back at the new customer. That does not restore
everything. If a case applies, it is shown in bold in the dialog:

| Case | Missing after assigning back |
|---|---|
| Merge (recipient, tag, newsletter) | the entries cannot be separated again |
| Person, group | the person's earlier groups, the group's newsletter selection |
| Website connection, target had one | the target's replaced connection is deleted |
| Form, mail server | label „(2)“, own address in mails, mail server choice of the drafts |

A replaced address (domain) of the target is not lost: it stays registered with the target and can be chosen again
in the settings.

| Desktop | Phone |
|---|---|
| ![Select recipients](../bilder/assign-concept/z01-recipients-desktop.png) | ![Select recipients](../bilder/assign-concept/z01-recipients-phone.png) |
| ![Preview before assigning](../bilder/assign-concept/z03-preview-desktop.png) | ![Preview before assigning](../bilder/assign-concept/z03-preview-phone.png) |
| ![Done](../bilder/assign-concept/z04-done-desktop.png) | ![Done](../bilder/assign-concept/z04-done-phone.png) |
| ![Not possible right now](../bilder/assign-concept/z05-blocked-desktop.png) | ![Not possible right now](../bilder/assign-concept/z05-blocked-phone.png) |
| ![Assign form](../bilder/assign-concept/z11-form-dialog-desktop.png) | ![Assign form](../bilder/assign-concept/z11-form-dialog-phone.png) |
| ![Newsletter, address, website connection](../bilder/assign-concept/z17-settings-desktop.png) | ![Newsletter, address, website connection](../bilder/assign-concept/z17-settings-phone.png) |
| ![Assign address](../bilder/assign-concept/z19-domain-dialog-desktop.png) | ![Assign address](../bilder/assign-concept/z19-domain-dialog-phone.png) |
| ![Assign website connection](../bilder/assign-concept/z20-website-dialog-desktop.png) | ![Assign website connection](../bilder/assign-concept/z20-website-dialog-phone.png) |

**States:** preview loading (placeholders in the shape of the content), loading failed („Erneut versuchen“), changed
in the meantime, no second customer yet, without the right (no button).

| Desktop | Phone |
|---|---|
| ![Preview loading](../bilder/assign-concept/z06-loading-desktop.png) | ![Preview loading](../bilder/assign-concept/z06-loading-phone.png) |
| ![Loading failed](../bilder/assign-concept/z23-load-error-desktop.png) | ![Loading failed](../bilder/assign-concept/z23-load-error-phone.png) |
| ![Changed in the meantime](../bilder/assign-concept/z07-changed-desktop.png) | ![Changed in the meantime](../bilder/assign-concept/z07-changed-phone.png) |
| ![No second customer](../bilder/assign-concept/z24-no-target-desktop.png) | ![No second customer](../bilder/assign-concept/z24-no-target-phone.png) |
| ![Without the right](../bilder/assign-concept/z08-no-right-desktop.png) | ![Without the right](../bilder/assign-concept/z08-no-right-phone.png) |

## Page of the person (card criterion 1)

Target of the row „Öffnen“ in „Personen & Rechte“, only for the administration of all customers; only there is the button
for a person. It shows **every** customer of the person as a block with its groups (changes take effect immediately),
per block „Anderem Kunden zuweisen“ (the block is the origin) and „Entfernen“, below them „Kunde hinzufügen“
(choose customer and groups). Everything also via MCP, with the same right and audit log: `person_customers` (actions `add`, `remove`, `unlock`,
list via `people`), assigning via `customer_assign`. The tools `personen`/`person_kunde` of the interim state
are given English names in the process, their `verschieben` is dropped.

**Removing the last customer** locks after a confirmation prompt (`disabled_at`, all sessions end; assignment and groups
stay stored). The locked page shows only „gesperrt“, the reason, „Entsperren“ and the stored
assignment as text: no badge „hat Zugang“, no „Zuweisen“, „Entfernen“ or „Hinzufügen“ until unlocked.
Assigning the only customer does not lock. Your own person cannot remove their last customer. Whoever administers all
customers needs no assignment and is not locked when the last customer is removed.

| Desktop | Phone |
|---|---|
| ![Page of the person](../bilder/assign-concept/z25-person-page-desktop.png) | ![Page of the person](../bilder/assign-concept/z25-person-page-phone.png) |
| ![Add customer](../bilder/assign-concept/z28-person-add-desktop.png) | ![Add customer](../bilder/assign-concept/z28-person-add-phone.png) |
| ![Assign person](../bilder/assign-concept/z22-person-dialog-desktop.png) | ![Assign person](../bilder/assign-concept/z22-person-dialog-phone.png) |
| ![Remove last customer](../bilder/assign-concept/z26-person-last-desktop.png) | ![Remove last customer](../bilder/assign-concept/z26-person-last-phone.png) |
| ![Locked](../bilder/assign-concept/z27-person-blocked-desktop.png) | ![Locked](../bilder/assign-concept/z27-person-blocked-phone.png) |

## Object inventory

From `migrations/0001–0035` (state of `origin/main`). Right and audit log are those named above for every row.

| Object, where the button is | Moves along (tables) | Conflict at the target customer | Blocked while |
|---|---|---|---|
| **Person**, page of the person, per customer block | `mandant_mitglieder`; groups are chosen at the target, old ones in `user_group_members` are dropped. Account, passkeys, devices stay with the person | already a member: only the old assignment ends, chosen groups are added. If it was the only customer: the person switches, is not locked | person administers all customers (needs no assignment) or is locked |
| **Group**, Personen & Rechte | `user_groups`, `user_group_rights`, on request the members then also belong to the target; `gruppe_newsletter` is removed | same name: „Name (2)“ | – |
| **Recipient**, list | `contacts`, `abos` (into the chosen newsletter), `contact_tags`, `tag_anmeldungen`, `email_changes`, `notify_log`; the checkbox „Einwilligung gilt dort“ is mandatory | same address: merge, the strictest status wins (unsubscribed stays unsubscribed), both proofs remain | a send to them is approved, running or paused |
| **Newsletter (list)**, settings | `abos`, their `contacts` including everything above, `tags`, `optin_ways`, `campaigns` including `fotos`; type in the name of the old customer | merge into the target's newsletter, whose texts and settings apply; the old customer keeps an empty one | as for recipient, for all its sends |
| **Tag**, Tags | `tags`, `contact_tags`, `tag_anmeldungen`, forms of this tag; addresses with only this tag move, others are created at the target (consent checkbox) | same name: entries are added to the existing tag. Same `kennung` with a different name: the tag gets `kennung-2`; the preview says that embeds with the old identifier have to be adjusted | a send with this tag is approved, running or paused, **or a draft selects it** (`campaigns.tag_id`, `campaign_tags`): the preview names the drafts, you take the tag out there |
| **Form**, forms | `optin_ways` with confirmation mail; its tag including entries if only this form uses it, otherwise the tag of the same name at the target; own address in mails falls back to the target's default | same name: „Name (2)“ | bot protection on and target without a key; its tag moves along and is selected in a send or draft as under „Tag“ |
| **Draft / send**, drafts, sends | `campaigns`, referenced `fotos`, figures from `deliveries`; addresses in the report stay with the old customer; a draft takes the target's mail server default, its tag selection is transferred to the target's tags of the same name | none | approved, running or paused; or a selected tag is missing at the target (otherwise the draft would go to everyone) |
| **Mail server**, mail servers | `mailserver` (credentials, sender, limits); drafts/newsletters using it fall back to the default | target has a default: added as a further one | an approved send uses it, or it is the default of the first customer (login mails) |
| **Address (domain)**, settings | row in `customer_hosts`, `mandanten.link_mode`, `link_url`; the old customer uses the system address again; old links: see below | target has one: new mails use the assigned one, the previous one stays registered with the target | – |
| **Website connection**, settings | `website_schluessel`, `turnstile_secret` | target has one: it is replaced, its website has to be set up again (stated in the preview) | – |

**Without a button of their own:** consent proofs, tags on persons and photos move with their object (a photo still
used elsewhere is copied). There are no templates. Colour, texts, privacy policy, legal notice, review addresses
are properties of the customer. The audit log stays. Imports are not stored. Sessions, login codes,
previews are short-lived. Server settings (`einstellungen`) apply to everyone. Customers are the target itself.

**Old links stay valid**, even after moving on several times and in any order. Today a
link token on a customer address (and under `/k/<kennung>`) is valid only for this customer. In future, customers between
which something was assigned have a common **link group** (new column `mandanten.link_group`, empty = only
oneself): every assignment of recipients, tags, forms, newsletter or address merges the groups of origin and
target. A token is valid on every address of its group. Groups are not split again, not even when
assigning back.

| Example | Group afterwards | Unsubscribe link from a mail of A |
|---|---|---|
| Recipient A → B, later B → C | A, B, C | valid |
| Recipient A → B, later address of A → C | A, B, C | valid |

Data and design are governed by the customer the entry belongs to now. When assigning, the `customer_hosts` row only changes
its customer and is not deleted. If an entry is dissolved in a merge, its
unsubscribe and confirmation tokens stay in `former_link_tokens (token, kind, contact_id)` and act on the remaining
entry. Tests in the build: both rows of the table and the link of a dissolved entry.

## The same via MCP

One tool `customer_assign`: `object_type` (`person`, `group`, `recipient`, `newsletter`, `tag`, `form`,
`campaign`, `mail_server`, `domain`, `website_connection`), `ids`, `target_customer`, for persons `group_ids`,
for recipients `target_newsletter`, for recipients and tags `consent_confirmed`. A call without a code returns the
preview and `confirmation_code`, a call with the code assigns; the code expires when the preview changes. The same
function in the core, so the same right, the same blocks, the same audit log. Endpoints of the UI:
`POST /verwaltung/api/assign/preview` and `POST /verwaltung/api/assign`.

## Build slices

One module `src/assign.rs` (preview + execute per object type), one dialog `AssignDialog.svelte`. Every step:
test red first, E2E with MariaDB and Mailpit, browser test light and dark, 390 px and desktop.

1. **Scaffold + person:** module, endpoints, dialog, `customer_assign`, audit log, 403 test. Take over the existing state in
   `k-8466046a-kunden` (page per person), do not rebuild it.
2. **Recipients:** merging, blocks, preview code; migration: `deliveries.contact_id` may be empty, `mandanten.link_group`,
   `former_link_tokens`.
3. **Forms, tags:** proofs, tags of the same name; migration: old website key for another 30 days.
4. **Drafts, sends:** photos, report figures; migration: record tag names on the send.
5. **Mail server, domain, website connection, groups:** the address uses `mandanten.link_group`.
6. **Newsletter (list):** combines 2–5.

Not in this build: deleting customers (2599BBF6), creating persons and their login (A47DE3A2). The page of the person
including adding, removing and locking belongs in step 1.
