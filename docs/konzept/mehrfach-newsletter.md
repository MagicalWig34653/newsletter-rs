# Concept: several newsletters in one installation, settings into the administration, login like Fleet

As of 9.12.2026 (second version after acceptance) · cards 5E69F4C5 (several newsletters), 6F928B30 (`.env` only for the start),
601B1325 (login like Fleet) · concept; stage B (data model) built on 10.12.2026, stage E (rights per newsletter) on 11.12.2026, the rest not yet

**Lino's words (9.12.):** „Das Newsletter System soll nicht nur für genau einen Newsletter sein, alles was Sinn macht per
PWA anpassbar.“ · „kann sich da bei Listmonk orientieren“ · „Warum stelle ich da Überschriften per env ein?“ ·
„Der Login von thermoctl-fleet gefällt mir und kann übernommen werden.“

**In short:**

1. Besides the **customer** (Mandant) there is now the **newsletter**: a list with its own texts, appearance (logo, colour),
   sender, website connection, accesses and subscribers. A person (one address) can be on any number of newsletters;
   every signup has its own proof and its own unsubscribe link. What is called “Newsletter” today
   (a single issue) is called **Versand** in the UI (already in the menu) and stays `campaigns` in the code.
2. The existing data becomes **“Newsletter 1”** (renaming possible). The migration only adds, copies signups
   into the new table `abos` and leaves the old columns in place; the way back is secured (section 3).
3. **Rights per newsletter:** groups get a selection “Alle Newsletter” or individual ones; the sending and
   recipient rights apply only there (section 5).
4. **`.env` only for the start:** of 65 names **8 entries** remain (address, database, two keys, stack name) plus
   4 only for special cases. Everything else moves into the administration, becomes fixed in the program or stack, comes into being by itself
   or is dropped. Every name is listed with “today”, “future” and reason in section 8.
5. **Login:** look and flow of thermoctl-fleet (two columns, illustration, logo, step indicator, account page),
   pictures 20–30. Whether password and authenticator code come back contradicts Lino's decision of 4.12.
   and is decision 1; **both variants have their own picture**.

All drafts are numbered “Entwurf 1” to “Entwurf 30” (files `e01-…` to `e30-…`, each `-hell` and
`-dunkel`; the PDF shows light, the dark ones are attached to the card). Total effort and order: section 10.
Open questions to Lino: section 11.

## 1. Inventory: how firmly is the model built for one newsletter?

| Area | Today | Location |
|---|---|---|
| **Recipients** | `contacts` carries status (`pending`, `subscribed`, `unsubscribed`, `cleaned`), consent, confirmation and unsubscribe token **in the person's row**. There is no assignment person ↔ list; the address is unique per customer. | `migrations/0001_contacts.sql`, `0004`, `0014`, `src/store.rs` |
| **Issues** | `campaigns` (subject, text, HTML, status) and `deliveries` (one send per person, unique per issue + person). Recipients of an issue = all `subscribed` of the customer. | `migrations/0003`, `src/versand.rs` |
| **Configuration** | Heading, introduction, button, topic of the signup page, accent colour and consent version per installation in `NEWSLETTER_*`; stage 2 puts them per customer into the database, the first customer still falls back to the environment. | `src/config.rs:199-241`, `.env.example`, migration `0020` on `k7/mandanten-stufe2` |
| **Texts and sender** | Sender, reply address and limits on the mail server (several per customer). Confirmation, welcome, unsubscribe mail and footer are fixed program texts without relation to a newsletter. | `migrations/0014`, `src/mailer.rs:45-170`, `src/web.rs:449-452, 830` |
| **Sending** | A new issue takes customer 1 and its default mail server, hard-coded. Throttling per mail server. | `src/versand.rs:115` |
| **Rights** | Groups and rights per customer (`user_groups.mandant_id`), superadmin and `mandant_mitglieder` in stage 2. **No rights per newsletter.** | `migrations/0010`, `0014`, `src/benutzer.rs:16-60` |
| **Public pages** | `/anmelden`, `/bestaetigen`, `/abmelden`, website route `/api/website/anmelden`, in stage 2 `/k/<kennung>/`. One signup = one person, one purpose. | `src/web.rs:169-230`, `src/website.rs` |
| **Assistant (MCP)** | Tools know `kunde`, not newsletters; `newsletter_liste` means the issues. | `src/mcp.rs:60-145` |

**Important:** tenants stage 2 (PR #25) has been on `main` since 10.12.2026; this concept builds on it
(customer, superadmin, customer texts).

## 2. Target model

```
Kunde (mandanten)                 Kennung /k/<kennung>/, Name, Vorgaben für alle seine Newsletter
 ├── Mailserver 1..n              wie heute
 ├── Newsletter 1..n   (neu)      Name, Kennung, Beschreibung, Sichtbarkeit (öffentlich / nur Einladung),
 │    │                           Logo, Akzentfarbe, Überschrift, Einleitung, Knopf, Thema, Einwilligungstext + Version,
 │    │                           Website-Schlüssel, Turnstile-Geheimnis, Texte der Mails, Fußzeile,
 │    │                           Mailserver (Vorgabe), Absendername/Antwort-an (leer = Mailserver),
 │    │                           Rückmeldeadresse, Prüfadressen, archiviert_am
 │    ├── Abos (neu)              Person ↔ Newsletter: Status, Einwilligung, Zeitpunkte, Tokens
 │    └── Versände (campaigns)   + newsletter_id; Empfänger = Abos dieses Newsletters
 ├── Kontakte (Person, Adresse)   Adresse, bereinigt/unzustellbar, Adressverlauf (gilt für alle Newsletter)
 └── Gruppen ↔ Newsletter (neu)   „Alle“ oder Auswahl; Rechte gelten dort
```

- **Customer vs. newsletter:** the customer separates data and access (isolation, as stage 2). The newsletter is a
  list *within* a customer. An address exists once per customer and can have several subscriptions there;
  between customers there is still nothing in common.
- **What applies per newsletter (card 5E69F4C5, target 1):** name, topic, signup page, **logo, accent colour**, consent,
  sender/mail server, report recipients, check addresses and **website key with Turnstile**. Each of these fields
  has a **default from the customer**: if it is empty on the newsletter, the customer's value applies (so a customer with one
  logo and one website does not have to enter anything twice). *Reason for key and Turnstile per newsletter:* two newsletters
  often hang on two websites; with its own key, the server of one website can never sign up for the other
  newsletter, and the Turnstile secret belongs to exactly one website address anyway. The customer keeps both only as a default.
- **`abos`:** `contact_id`, `newsletter_id`, `status` (`pending`, `subscribed`, `unsubscribed`), `source`,
  `consent_text_version`, `signup_at`, `confirmed_at`, `unsubscribed_at`, `confirm_token`, `confirm_expires_at`,
  `unsubscribe_token`; unique per (person, newsletter). The tokens move here from `contacts`: an
  unsubscribe link in a mail unsubscribes **only this newsletter**.
- **`cleaned` (undeliverable)** stays on the person: a dead address is dead for all newsletters.
- **Consent version** is no longer a manual variable: if someone changes the consent text, the program assigns
  a new version (running number 1, 2, 3 …, plus the date; draft 16 shows it like that); earlier signups keep theirs.
- **Identifier** (`praxis-neuigkeiten`) is unique per customer and stays the same on renaming (links in sent
  mails remain valid, as with customer identifiers).
- **Logo:** image file (PNG, JPG or WebP, at most 200 kB) per newsletter, stored in the database and served under
  `/logo/<kennung>`; it appears on the signup page and in the head of the mails. **No SVG**, because an
  uploaded SVG file can contain scripts. No media builder like Listmonk's results from this.
- **Not adopted:** a third tree level (customer → brand → newsletter). Two levels are enough for “several
  newsletters, also for several customers”.

### 2.1 Public routes

| Route | Behaviour |
|---|---|
| `/anmelden` | Only one public newsletter: form as today. Several: **selection page** with a checkbox per newsletter (draft 14). |
| `/anmelden/<newsletter>` | Form of this newsletter, texts from its page (also as a link for website and posters). Under `/k/<kunde>/…` for further customers. |
| Confirmation | **A confirmation mail of its own per subscription**, naming the newsletter. Even if the address is already confirmed elsewhere (consent applies per purpose). The outward answer is always the same (does not reveal whether the address is known). |
| Unsubscribe | Link in the issue: “Von *Praxis-Neuigkeiten* abmelden”; the page then offers “Auch von allen anderen Newslettern abmelden”. One-click unsubscribe in the mail program (header) per subscription. |
| Website route | `POST /api/website/anmelden` gets the optional field `newsletter` (identifier, part of the signature); without it the customer's default newsletter applies. `sdk/php` gets a parameter, existing callers run unchanged. |
| Not public | “Nur Einladung”: not on the selection page, `/anmelden/<kennung>` returns 404; signup only by invitation from the administration (confirmation stays mandatory). |

### 2.2 Mails per newsletter

Confirmation, welcome, footer (address/imprint, unsubscribe note) and subject addition can be set per newsletter;
empty = the program's default text (as today). Sender name and reply address may differ per newsletter,
the **sender address stays on the mail server** (SPF/DKIM hang on the domain). Whoever needs a different address
creates another mail server and selects it in the newsletter. The test mail rule (approval only after
a test mail to the check addresses) applies per issue unchanged; the check addresses come from the newsletter.

## 3. Moving the existing data to “Newsletter 1”

**Principle:** extend, switch over, clean up only much later. Migration `0021_newsletter.sql`
(number after stage 2 `0020`).

| Step | What happens | Data loss? |
|---|---|---|
| 1. Backup | `update.sh` backs up the database before the migration (exists). Additionally, beforehand a dry-run report “customers, contacts per status”. | – |
| 2. New tables | `newsletters` (per customer one entry “Newsletter 1”, default), `abos`, `gruppe_newsletter`. | no |
| 3. Copy | Copy from `contacts` into `abos` (one database query) (status, proofs, times, **tokens unchanged**, so that all links already sent remain valid). `campaigns.newsletter_id` is set to “Newsletter 1”. Groups: `gruppe_newsletter` = “Alle”. | no |
| 4. Texts once | From environment/customer: heading, introduction, button, topic, consent version, feedback address, check addresses into “Newsletter 1” (see 6.2). Timestamp `newsletters.env_uebernommen`; later the environment changes nothing any more. | no |
| 5. Check at start | `newsletter migrate` reports: number of `abos` = number of `contacts` per customer, every issue has a newsletter, no orphan. If anything deviates, the job aborts before the new version starts. | – |
| 6. Mirror | As long as there is **exactly one** newsletter per customer, `contacts` and `abos` are the same. **Built in stage B (direction reversed):** `contacts` stays the source, every write place and every migration update `abos` accordingly (ADR 10.12.); since stage C (ADR 16.12.) the public routes work on `abos` and `contacts` mirrors the person. | – |
| 7. Clean up (later, own approval) | A later version removes the old columns (`contacts.status`, tokens, proofs). Not part of this build. | only after approval |

**Way back:** (a) going back to the image before it (`update.sh --rollback`) works **as long as every customer has exactly
one newsletter**: the old image reads the mirrored columns. As soon as a second newsletter exists,
the old image would ignore newsletter 2 and would not know the unsubscribe from newsletter 2 when sending;
then (b) applies. (b) Restore the database from the backup before the migration (loss: changes since the update).
When creating the **second** newsletter the administration shows a warning: “Danach ist der einfache Rückweg
auf die vorige Fassung nicht mehr möglich.” (Pattern: stage 2, “back only as long as there is exactly one customer”.)
`scripts/update-probe.sh` gets a run “update → create second newsletter → way back refused”.

**Tests (red first):** migration test against a database at the state of `0020` with contacts in all statuses,
tokens and history; E2E: an unsubscribe link and confirmation link sent before the update remain valid afterwards.

## 4. UI paths in the PWA

Drafts: `docs/bilder/konzept-mehrfach/eNN-…-hell.png` and `-dunkel.png` (desktop 1120 px, phone 390 px), source
`docs/konzept/mehrfach-skizzen.html`, generated with `node scripts/konzept-skizzen.mjs`. Texts in the pictures are
example values (Beispielpraxis, `example.test`). Explanations are here in the captions, not in the picture.

### 4.1 Choosing and creating newsletters

![Draft 1](../bilder/konzept-mehrfach/e01-newsletter-seite-desktop-hell.png)

**Draft 1 · Newsletter page, desktop.** *Check here:* a card per newsletter, switcher “Newsletter” next to “Kunde”,
one primary button “+ Newsletter anlegen”. With only one newsletter the administration looks as today: no switcher,
only the page “Newsletter” under Verwaltung.

| | | |
|---|---|---|
| ![Draft 2](../bilder/konzept-mehrfach/e02-newsletter-seite-handy-hell.png)<br>**Draft 2 · Newsletter page, phone.** One switcher in the header bar, the customer is in the menu ☰. | ![Draft 3](../bilder/konzept-mehrfach/e03-umschalter-handy-hell.png)<br>**Draft 3 · Switcher opened.** Selection as a sheet from below, “Alle” is allowed. | ![Draft 4](../bilder/konzept-mehrfach/e04-alternative-reiter-handy-hell.png)<br>**Draft 4 · Alternative: tabs instead of switcher.** Newsletters as chips below the header bar. |

**Two ways of choosing, with a recommendation:**

| | Draft 2/3: switcher (recommendation) | Draft 4: tabs |
|---|---|---|
| Advantage | Same operation as the customer switcher; takes only one line on the phone; the choice applies to all pages (recipients, sends) | All newsletters at a glance, one tap instead of two |
| Disadvantage | One tap more until the selection | With more than 3–4 newsletters the bar scrolls; visually duplicates the customer switcher; applies only on this page |
| If you choose it | Default | Only on the page “Newsletter”; other pages would still need the switcher |

- **The switcher** appears **only with more than one newsletter**. It works like the customer switcher: the choice goes with
  every request (`X-Newsletter`), every tab remembers its own. “Alle” is allowed for overview and recipients;
  for a new send one newsletter is chosen (default: the active one).
- **Page “Newsletter”** (area Verwaltung): cards with name, visibility, subscribers, open confirmations,
  last send, sender. Actions on every card: edit, open signup page/copy link, archive.
- **Archive instead of delete:** an archived newsletter accepts no signups, sends nothing,
  keeps subscriptions, reports and proofs. Deleting exists only for a newsletter **without** subscriptions and sends.

**Creating** (dialog with name, address of the signup page, “Kopie von”, visibility). “Kopie von” takes over texts, logo,
mail server and footer, subscribers **never**. The address is derived from the name and can be changed before the first save.
Then the edit page opens (draft 11).

| | |
|---|---|
| ![Draft 5](../bilder/konzept-mehrfach/e05-anlegen-dialog-desktop-hell.png)<br>**Draft 5 · Create newsletter, desktop,** here for the **second** newsletter: the yellow warning about the way back appears only then (section 3). It is missing for the first newsletter of a new customer. | ![Draft 6](../bilder/konzept-mehrfach/e06-anlegen-dialog-handy-hell.png)<br>**Draft 6 · Create newsletter, phone,** as a sheet from below, one primary button, below it “Abbrechen”. |

**Empty and without right:**

| | | | |
|---|---|---|---|
| ![Draft 7](../bilder/konzept-mehrfach/e07-leer-desktop-hell.png)<br>**Draft 7 · No newsletter yet, desktop.** | ![Draft 8](../bilder/konzept-mehrfach/e08-leer-handy-hell.png)<br>**Draft 8 · No newsletter yet, phone.** Says why the page is empty and offers “Ersten Newsletter anlegen”. | ![Draft 9](../bilder/konzept-mehrfach/e09-ohne-recht-desktop-hell.png)<br>**Draft 9 · Not permitted, desktop.** | ![Draft 10](../bilder/konzept-mehrfach/e10-ohne-recht-handy-hell.png)<br>**Draft 10 · Not permitted, phone.** Names the group and whom to ask; no dead button. |

### 4.2 Texts, appearance and website per newsletter

![Draft 11](../bilder/konzept-mehrfach/e11-texte-desktop-hell.png)

**Draft 11 · Edit newsletter, tab “Anmeldeseite”, desktop.** *Check here:* tabs Allgemein · Anmeldeseite · Mails ·
Absender & Versand · Website · Zugriff; on the left the fields (logo, accent colour, heading, introduction, button, consent),
on the right the preview.

**One saving model, no second one:** nothing is saved while typing. As soon as something has changed, it says at the top
“Ungespeicherte Änderungen”; the preview already shows the new state, the public signup page changes only
after **“Änderungen speichern”** (then immediately, no restart, no rollout). “Verwerfen” resets. Every
saved change is in the log (without addresses). A changed consent text gets
a new version on saving (only a note, no compulsion).

| | |
|---|---|
| ![Draft 12](../bilder/konzept-mehrfach/e12-texte-handy-hell.png)<br>**Draft 12 · Texts, phone.** Fields one below the other, the preview opens via “Vorschau ansehen”. | ![Draft 13](../bilder/konzept-mehrfach/e13-website-desktop-hell.png)<br>**Draft 13 · Tab “Website”, desktop.** Key per newsletter, “Neuen Schlüssel erzeugen” requires renewed confirmation (section 9.5); empty fields fall back to the customer. |

### 4.3 Public pages

| | |
|---|---|
| ![Draft 14](../bilder/konzept-mehrfach/e14-auswahlseite-handy-hell.png)<br>**Draft 14 · Signup page with selection, phone.** Checkbox per newsletter, logo and colour from the newsletter, note about one confirmation mail each. | ![Draft 15](../bilder/konzept-mehrfach/e15-abmeldeseite-handy-hell.png)<br>**Draft 15 · Unsubscribe page, phone.** After unsubscribing from one newsletter it offers “Auch von allen anderen Newslettern abmelden”. |

With exactly one public newsletter the signup page looks as today (heading, introduction, button from
this newsletter). If a newsletter is preselected (`/anmelden/<kennung>`), it is ticked at the top, further ones can be
shown. Mandatory field: at least one checkbox.

### 4.4 Subscribers on several lists

![Draft 16](../bilder/konzept-mehrfach/e16-abos-desktop-hell.png)

**Draft 16 · One person, table of subscriptions, desktop.** *Check here:* own status and proof per newsletter,
action in every row (unsubscribe, send mail again). Phone: **draft 17** (one card per subscription).

![Draft 17](../bilder/konzept-mehrfach/e17-abos-handy-hell.png)

- **Recipient list:** filter newsletter; column with chips “Praxis-Neuigkeiten, Rezepte”. Count per newsletter.
- **Single view:** “Zu weiterem Newsletter einladen” always triggers the confirmation mail (staff never set
  active without confirmation, decision of 8.12.). Unsubscribe per subscription; signing up again after an unsubscribe can only be done by the
  person themselves (decision of 8.12., applies per subscription).
- **Address change** (existing) changes the person's address for all subscriptions.
- **Import:** selection “In Newsletter” (one target per file); the import check shows how many are already in this
  newsletter. **Export:** filtered by permitted newsletters.

### 4.5 Sends

A draft carries the newsletter (mandatory, no longer changeable after approval, like the mail server); the number of recipients in the
approval names the newsletter. The test mail goes to its check addresses. The assistant (MCP) gets the
parameter `newsletter` (like `kunde`): if there is only one permitted, no specification is needed, otherwise it asks.
The existing tool `newsletter_liste` (it lists the sends) keeps its name (backwards compatibility);
**new** is `newsletter_uebersicht` for the newsletters themselves. What the assistant can do, the person can do in the UI
(drafts 1 to 13), and vice versa.

## 5. Rights per newsletter

![Draft 18](../bilder/konzept-mehrfach/e18-rechte-desktop-hell.png)

**Draft 18 · Rights per group, desktop.** *Check here:* the group chooses newsletters on the left, rights on the right (with “exportieren”, “importieren”, “abmelden”, as in the text), at the bottom a sentence about the visibility of recipients. Phone: **draft 19**.

![Draft 19](../bilder/konzept-mehrfach/e19-rechte-handy-hell.png)

**Preliminary work:** `docs/konzept/mandanten.md` on `k7/mandanten-stufe2` (groups per customer, superadmin,
`mandant_mitglieder`). Building on that, without a second system:

- **Two kinds of rights.** *Newsletter rights* apply only to the newsletters assigned to the group:
  `kontakte.lesen/anlegen/aendern/abmelden/export` (subscriptions of this newsletter), `versand.lesen/bearbeiten/freigeben`,
  `assistent.lesen/versenden`, `import.ausfuehren`, new **`newsletter.bearbeiten`** (texts, signup page, mails,
  check addresses). *Customer rights* apply to the whole customer: new **`newsletter.verwalten`** (create, archive,
  visibility, identifier), `mailserver.verwalten`, `kunde.verwalten`, `benutzer.verwalten`, `gruppen.verwalten`,
  `einstellungen.lesen`.
- **Assignment:** table `gruppe_newsletter (group_id, newsletter_id)` plus switch `alle_newsletter` on the group
  (**default for existing and new groups: all**; a newsletter created later is immediately visible to “all”
  groups). Whoever is in several groups gets the union (per newsletter the sum of the rights of the
  groups that contain it). Superadmins have everything everywhere (stage 2 stays).
- **Central enforcement:** one function “may person P use right R for newsletter N?” in the program; every query of
  recipients, sends, imports, exports, reports and every MCP tool takes its newsletter filter from it. There is
  no path that reads subscriptions without a filter (test: matrix test per right × newsletter × person, API and UI).
- **Visibility of people:** whoever may only newsletter A sees people with a subscription in A, there the status, **not**
  the subscriptions in B. The address itself is visible because it belongs to A. Actions (unsubscribe, invite) only for
  permitted newsletters.
- **Groups existing today** (“Verwaltung”, “Adresspflege”) get “all newsletters” and the new right
  `newsletter.verwalten` or `newsletter.bearbeiten` following the pattern of the migration of `mailserver.verwalten`;
  nothing changes for existing people.
- **Passkeys, sessions, OAuth tokens of the assistant** inherit the person's rights; a token never sees more than the
  person.

**State of stage E (11.12.2026):** built are `gruppe_newsletter` with the switch `alle_newsletter` (from migration `0021`, the
default “all” keeps the existing state), the central check `src/rechte.rs` (`Zugriff`, `Umfang`: per right the set of
newsletters, as SQL building blocks for contacts and sends), the group screen with newsletter selection, the
newsletter parameter of all assistant tools (`newsletter`: identifier, name or number) and the recipients per newsletter
at approval. An object outside the scope gives “not found” (404), never “forbidden”. The matrix test
(`tests/rechte.rs`) checks per right × newsletter × person via the HTTP interface and scans the source code: every
query on `contacts`, `abos`, `campaigns` or `deliveries` in a file under `src/` carries a newsletter filter or the marker `// nl-frei: Grund`. Pictures of the group view: `docs/abnahme/rechte-je-newsletter.md`.
**State of 17.12.2026 (card 90E4E155):** `newsletter.bearbeiten` (name) and `newsletter.verwalten` (identifier) are built,
via `POST /verwaltung/api/newsletter/{id}/name` or `…/kennung` and the assistant tool `newsletter_aendern`;
migration `0027` gives them to the existing groups. The remaining items (texts, mails, check addresses, creating,
archiving, visibility) come with stage D and hang on the same rights; the descriptions in `RECHTE` then grow
with them.
**Not yet built:** page “Newsletter” and creating subscriptions in a second newsletter (stage C/D).

## 6. What Listmonk has, we adopt, we leave out

Source: documentation and a throwaway clone (local, own containers, only invented data, nothing to the network, removed
at the end): looked at UI, settings, lists, templates, roles and public pages. **Only ideas and
flows**, no code, no branding, no texts.

| Listmonk has | Adopt? | How with us | Reason |
|---|---|---|---|
| **Lists** (public/private, double/single opt-in, tags, description) | **adopt**, adapted | Newsletter: public / invitation only, always double opt-in. No tags. | Opt-in per list is legally right; single opt-in contradicts our rule “never active without confirmation”. With few newsletters nobody needs tags. |
| **Subscriber on several lists**, status per list membership (unconfirmed/confirmed/unsubscribed) | **adopt** | Table `abos` | Core of the task. |
| **Campaigns** choose one or more lists | **adopt**, one list | A send belongs to one newsletter. | Simpler report and proof; several targets without double sending would be possible later (`deliveries` is unique per person). |
| **Templates** (HTML frame, campaign/transaction) | **later** | Footer, logo and accent colour per newsletter; the assistant delivers the complete HTML. | A template builder is a lot of UI for little benefit; the footer covers the imprint, logo and colour the appearance. |
| **Roles**: user role + list role (read/manage per list) | **adopt**, simplified | Group = rights + newsletter selection in one | Two separate roles double the maintenance; our groups already carry rights. |
| **Public signup page** with list selection, name optional | **adopt** | Selection page with checkboxes; name not asked | Data minimisation: we store only the address. |
| **Unsubscribe/preferences page** (“manage preferences”, unsubscribe all, data export, deletion) | **adopt** (unsubscribe per subscription + “all”) | Data export/deletion on request still via the administration | One page less to build and secure; requests are rare. |
| **Double opt-in mail** with list in the text, resending possible | **adopt** | Confirmation mail names the newsletter; “Mail erneut senden” in the single view | Proof per newsletter. |
| **Public archive** of campaigns, RSS | **leave out** | – | No task; changes the data protection framework. |
| **Segments via SQL query** | **leave out** | – | Danger: free SQL input; need unclear. |
| **Bounce management** (IMAP, webhooks) | **leave out** | `cleaned` stays manual/via import | Already “Nicht Teil” in the concept (mandanten.md). |
| **Tracking** (opens, clicks) | **leave out** | – | Data protection; Listmonk lets you switch it off. |
| **Media upload, S3** | **leave out** | Photos as before (`fotos`) | Decided on 4.12. |
| **Settings page** (site name, logo, sender, limits per SMTP, privacy options) | **adopt** as a pattern | One page per level (customer, newsletter), saving takes effect immediately | Shows how much Listmonk puts into the UI: everything except database and address. |
| **Several SMTP servers** | already there | Mail servers (stage 1) | – |

## 7. What can be set via the PWA (list)

| Setting | Level | Right | Today |
|---|---|---|---|
| Name, identifier, description, visibility, archive | Newsletter | `newsletter.verwalten` (create/archive), `newsletter.bearbeiten` (name, description) | – (new) |
| Logo, accent colour (default: customer) | Newsletter | `newsletter.bearbeiten` | accent colour: environment / customer; logo: does not exist |
| Heading, introduction, button, topic, consent text | Newsletter | `newsletter.bearbeiten` | environment / customer (stage 2) |
| Confirmation, welcome, unsubscribe text, footer | Newsletter | `newsletter.bearbeiten` | fixed in the program |
| Sender name, reply to | Newsletter (empty = mail server) | `newsletter.bearbeiten` | mail server |
| Mail server (default for sends) | Newsletter | `newsletter.bearbeiten` | per send |
| Feedback address, check addresses | Newsletter (default: customer) | `newsletter.bearbeiten` | environment / customer |
| Website key, Turnstile secret (default: customer) | Newsletter | `newsletter.bearbeiten`, with renewed confirmation | stage 2: per customer |
| Who may do what on this newsletter | Group | `gruppen.verwalten` | – |
| Mail server, credentials, limits | Customer | `mailserver.verwalten`, with renewed confirmation | stage 1 |
| Name, identifier, defaults (colour, logo, key, feedback address) | Customer | `kunde.verwalten` | stage 2 |
| Import subfolder of the assistant per customer | Customer | superadmin | environment |
| Assistant reachable from outside (on/off) | Installation | superadmin, with renewed confirmation | environment (`NEWSLETTER_MCP_HTTP`) |
| Allowed photo sources | Installation | superadmin, with renewed confirmation | environment |
| Network of the proxy (detected, can be overridden by hand) | Installation | superadmin, with renewed confirmation | environment (`NEWSLETTER_TRUSTED_PROXIES`) |
| Verbose log (1 hour) | Installation | superadmin | environment (`RUST_LOG`) |
| People, invitations, passkeys | Installation/customer | `benutzer.verwalten` | exists |

The installation settings are shown in **draft 29 (desktop) and draft 30 (phone)**.

| | |
|---|---|
| ![Draft 29](../bilder/konzept-mehrfach/e29-installation-desktop-hell.png)<br>**Draft 29 · Settings of the installation, desktop.** *Check here:* what used to be in the `.env` and is now a switch. | ![Draft 30](../bilder/konzept-mehrfach/e30-installation-handy-hell.png)<br>**Draft 30 · the same on the phone.** |

**Not into the UI** (because they carry the UI itself): database, public address and passkey domain,
encryption key. Everything beyond that is in section 8.

## 8. Inventory of the `.env` (card 6F928B30)

Source: `.env.example` (59 entries), `deploy/swarm/config-registry.tsv` (61 names, of which `DB_PASSWORD` and `DATABASE_URL`
are not in the template) and `src/config.rs` (four further names: `NEWSLETTER_LISTEN`, `NEWSLETTER_TRUST_PROXY`,
`DATABASE_URL_FILE`, `SMTP_PASS_FILE`). Together **65 names**; `NEWSLETTER_REVISION` is a build value and not a setting.
Secrets are never in plain text in docs or card; here only names.

**Yardstick of the card:** only what is settled before the first process and what the program cannot know or
derive itself belongs in the `.env`. Everything else belongs in the administration (V), is fixed in the program or in the stack (F), comes into being
by itself (E), is state of a script instead of a setting (Z) or is dropped (A). **B** = stays in the `.env`,
**S** = stays, but only in special cases (commented out in the template).

### 8.1 Answer to “Why do I set headings via env?”

Because the program was built as **one customer, one newsletter**: everything that distinguished one installation from another
went into the environment. With mail servers (stage 1) and customers (stage 2) that is outdated; the texts are
the last group still hanging there, and they belong to the newsletter.

### 8.2 Every variable: today, future, reason

| Variable | Today (default, where read) | Future | Reason |
|---|---|---|---|
| `NEWSLETTER_PUBLIC_URL` | mandatory; base of all links, the passkey domain and the assistant route | **B** | Without it the program does not know under which address it is reachable; deriving it from the request would be unsafe (links in mails, passkey domain). |
| `DB_HOST` | mandatory (Swarm); empty = bundled MariaDB (Compose) | **B** | Without a database there is no administration in which to enter it. |
| `DB_PORT`, `DB_NAME`, `DB_USER` | 3306, `newsletter`, `newsletter` | **B** (only on deviation) | like `DB_HOST`; the default applies if nothing is there. |
| `DB_PASSWORD` (secret) | mandatory; in Swarm only as a secret | **B** | like `DB_HOST`; a database password cannot be in the database. |
| `NEWSLETTER_ENCRYPTION_KEY` (secret) | mandatory; key for the mail server passwords | **B** | Must never be in the database it protects. |
| `STACK` | `newsletter`; name of the stack, from it the names of the secrets | **B** | The operations script needs the name before anything runs. `COMPOSE_PROJECT_NAME` is the same value and is dropped. |
| `NEWSLETTER_SWARM_PORT`, `NEWSLETTER_PORT` | 38090 (Swarm), 8080 (Compose); host port for the proxy | **S** as one name `NEWSLETTER_PORT` | Only needed if the default is taken on the server (second stack). Two names for the same thing were legacy. |
| `NEWSLETTER_BACKUP_COMMAND` | empty = `update.sh` asks | **S** | Operation of the server, not a value of the program; the query of `update.sh` stays the normal way. |
| `NEWSLETTER_PASSKEY_RP_ID`, `NEWSLETTER_PASSKEY_ORIGIN` | empty = from the public address | **S** | Normally derived from `NEWSLETTER_PUBLIC_URL`. Only needed if the administration runs under another domain; a change makes all passkeys invalid and belongs in the operator's hand. |
| `NEWSLETTER_IMAGE` | `ghcr.io/…/newsletter-rs`; image without tag | **F** | The image is the product: fixed in the stack (as the card requires, “fest im Programm”). Whoever needs an own image calls `update.sh --image`. |
| `NEWSLETTER_IMAGE_TAG`, `NEWSLETTER_IMAGE_TAG_PREVIOUS`, `NEWSLETTER_MIGRATE_ON_START` | empty; set by `update.sh` itself | **Z** | That is state, not a setting: `update.sh` remembers it in its own file (`.stand`), no longer in the `.env` that a person maintains. |
| `NEWSLETTER_REPLICAS` | 1 | **S** (Swarm only) | Settable since 14.12. (card 538EB068): number of instances of the general service `app`; with a preferred node it is the standby on the other nodes. Throttling and lockout count per replica and start over on the switch to the standby; the limit for all is set by the proxy's rate limit, not by a shared counter in the database. |
| `NEWSLETTER_BEVORZUGTER_NODE` | empty = one service, Swarm distributes freely | **S** (Swarm only) | On this node a service of its own `app-bevorzugt` runs with its own port (card 538EB068, Lino 14.12.: the own port stays); `app` runs on the other nodes. The proxy calls the preferred port first, the general one only as a standby (`backup`). No watcher, no Docker socket. Operation of the cluster, not a value of the program. |
| `NEWSLETTER_BEVORZUGT_REPLICAS` | 1 | **S** (Swarm only) | Number of instances of `app-bevorzugt`; only takes effect with a preferred node. |
| `NEWSLETTER_BEVORZUGT_PORT` | 38091 | **S** (Swarm only) | Host port of `app-bevorzugt` (must differ from the general port `NEWSLETTER_SWARM_PORT`, 38090); only takes effect with a preferred node. |
| `NEWSLETTER_CPU_LIMIT`, `NEWSLETTER_MEMORY_LIMIT` | 1.0, 256M | **F** | Fixed in the stack (value never changed). Whoever has to change it for a special case does so on the running service with `docker service update`; an entry in the `.env` tempts people to tamper. |
| `RUST_LOG` | `info` | **F** + **V** | Fixed `info`. For troubleshooting there is the switch “Ausführliches Protokoll” in draft 29, which resets itself after one hour (otherwise a server accidentally stays in debug mode). |
| `NEWSLETTER_LISTEN` | `0.0.0.0:8080` in the container | **F** | Port in the container; whoever changes it breaks the healthcheck. From outside only `NEWSLETTER_PORT` counts. |
| `NEWSLETTER_TRUSTED_PROXIES` | empty = trust no header; then behind a proxy the program only sees its address, throttling counts all visitors as one | **E** + **V** | **Detect the proxy network automatically:** the program trusts `X-Forwarded-For` only if the connection comes from a private network (Docker network, 10/8, 172.16/12, 192.168/16, loopback). If it comes directly from the internet, the value is ignored. Detected and overridable in draft 29. |
| `NEWSLETTER_ACCENT_COLOR` | `#0054a3`; whole installation | **V** per newsletter (default customer) | Card: per newsletter. Taken over at the first start into newsletter 1 and the customer. |
| `NEWSLETTER_SIGNUP_HEADING`, `NEWSLETTER_SIGNUP_INTRO`, `NEWSLETTER_SIGNUP_BUTTON`, `NEWSLETTER_TOPIC` | “Newsletter”, introductory sentence, “Anmelden”, empty | **V** per newsletter | The occasion of the question: texts belong to the newsletter. |
| `NEWSLETTER_CONSENT_VERSION` | `2026-12`; by hand | **V** (by itself) | The version comes into being when the consent text is changed (section 2). |
| `NEWSLETTER_REPORT_TO`, `NEWSLETTER_MCP_TEST_ADDRESSES` | empty; report and check addresses | **V** per newsletter (default customer) | People change; a restart for that is wrong. |
| `NEWSLETTER_MCP_HTTP` | `aus`; `an` makes `/mcp` public | **V** (superadmin) | Card: administration. Switch in draft 29, with renewed confirmation and log entry; if it is off, `/mcp` answers with 404. The security boundary is the confirmation, not the restart. |
| `NEWSLETTER_MCP_IMPORT_DIR` | empty = off; folder in the container | **V** per customer (superadmin) | The mount folder stays operation of the stack (fixed `/import`); which subfolder belongs to which customer is administration. |
| `NEWSLETTER_FOTO_QUELLEN` | empty = off; allowed origins of chat photos | **V** (superadmin) | The list changes with new chat providers; the security aspect (fetching foreign addresses) allows only superadmins with renewed confirmation. |
| `NEWSLETTER_WEBSITE_KEY`, `NEWSLETTER_TURNSTILE_SECRET` (secrets) | stage 2: per customer in the database, encrypted; environment only takeover | **V** per newsletter (default customer) | Card: per newsletter (draft 13). The environment is only the one-time source for newsletter 1. |
| `NEWSLETTER_SEND_MAX_ATTEMPTS`, `NEWSLETTER_SEND_POLL_MS` | 4, 5000 ms | **F** | Nobody sets this in operation. The tests set them via a test hook (only in the test run). |
| `NEWSLETTER_TURNSTILE_VERIFY_URL` | address of the Turnstile service | **F** | The address of the service is fixed; tests set it via the test hook. |
| `DB_PASSWORD_SECRET`, `ENCRYPTION_KEY_SECRET`, `WEBSITE_KEY_SECRET`, `TURNSTILE_SECRET_SECRET`, `DATABASE_URL_SECRET` | empty = `<STACK>_<Zweck>` | **F** | Names of the Swarm secrets always follow the rule `<STACK>_<Zweck>`; a renaming never happened. The two website secrets are dropped with the takeover. |
| `NEWSLETTER_PLATFORM` | `linux/amd64` | **F** | The image is multi-arch; Docker chooses itself. |
| `MARIADB_DATABASE`, `MARIADB_USER` | `newsletter` (bundled MariaDB, Compose) | **F** | Equal to `DB_NAME` and `DB_USER`; a second name for the same value. |
| `MARIADB_PASSWORD`, `MARIADB_ROOT_PASSWORD` (secrets) | by hand (Compose) | **E** | `setup.sh` generates them randomly and puts them into a file with permissions 0600; a person never has to know them. |
| `COMPOSE_PROJECT_NAME` | `newsletter` | **F** | Equal to `STACK`. |
| `MAILPIT_UI_PORT` | 8025 | **F** | Only for development and test (Mailpit); belongs in the development file of Compose, not in the operating `.env`. |
| `NEWSLETTER_SENDER_NAME`, `SMTP_HOST`, `SMTP_PORT`, `SMTP_TLS`, `SMTP_USER`, `SMTP_FROM`, `SMTP_PASS`, `SMTP_PASS_FILE`, `NEWSLETTER_SEND_PER_MINUTE`, `NEWSLETTER_SEND_PER_HOUR`, `NEWSLETTER_SEND_PER_DAY` | empty; since stage 1 only one-time source for the first mail server | **A** | Remove in the clean-up version (section 3, step 7); until then a warning in the log. |
| `NEWSLETTER_TRUST_PROXY` | old switch variable, today aborts the start | **A** | Delete the entry. |
| `DATABASE_URL`, `DATABASE_URL_FILE` | old way, whole database address | **A** | Stays only for the way back to the previous version, delete afterwards. |

**Result:** of 65 names **8 stay in the `.env`** (`NEWSLETTER_PUBLIC_URL`, `DB_HOST`, `DB_PORT`, `DB_NAME`, `DB_USER`,
`DB_PASSWORD`, `NEWSLETTER_ENCRYPTION_KEY`, `STACK`), three of them only on deviation from the default; plus **4 only for
special cases** (`NEWSLETTER_PORT`, `NEWSLETTER_BACKUP_COMMAND`, `NEWSLETTER_PASSKEY_RP_ID`, `NEWSLETTER_PASSKEY_ORIGIN`).
The rest: 14 into the administration, 21 fixed in stack or program or coming into being by itself, 3 state of the scripts, 14 legacy.
The `.env.example` shrinks from 59 to 12 lines; `config-registry.tsv` and `settings.sh` follow (test
`scripts/test-deploy-skripte.sh` keeps both the same). Where this deviates from the card: nowhere; the card
names about 8, here there are 8 plus 4 special cases with reasons.

### 8.3 One-time takeover of the old values

As with mail servers (decision of 5.12.) and website keys (7.12.): at the **first start after the update**,
as long as `newsletters.env_uebernommen` is empty, the program creates “Newsletter 1” in one transaction with a row lock
and fills it from the values (heading, introduction, button, topic, consent version, accent colour, website key,
Turnstile, feedback address, check addresses); customer 1 holds the same values as defaults. It likewise takes over the
switches of the installation (`NEWSLETTER_MCP_HTTP`, photo sources, proxy network, if something was there). Set the timestamp
even if nothing was in the environment. After that only the administration applies; if the values are still in `.env`, the
program writes a note into the log (“… is still in the environment but no longer applies”), never a silent overwrite.
**Change compared to stage 2:** there the first customer still falls back to the environment permanently; that is dropped, otherwise
an old `.env` entry keeps silently changing texts that someone set in the administration. `setup.sh`/`settings.sh` no longer ask for
any of these values.

## 9. Login like Fleet (card 601B1325)

### 9.1 Actual: Fleet

Locations in the Fleet repo (read only): `fleet/ui_auth.py`, `fleet/webauthn_auth.py`, `fleet/totp_crypto.py`,
`fleet/templates/ui/login.html`, `invite.html`, `webauthn_account.html`, pictures `docs/ui-redesign/login-*.png`, `konto-*.png`.

| Building block | Fleet |
|---|---|
| **Page** | Two columns: on the left a brand area with logo, slogan and illustration, at the bottom the line “Einblicke, die Privatsphäre respektieren”; on the right the form, at the bottom “Geschützter Zugang”. On the phone only the form. Step indicator “1 Anmelden · 2 Bestätigen”. Without JavaScript one form with all fields. |
| **Flow** | User name + password (Argon2) → six-digit code of the authenticator app (TOTP, replay protection, ±30 s, secret AES-GCM encrypted) **or** passkey as an alternative (“oder ohne Passwort”, “oder anders bestätigen”). The code is checked automatically after the sixth digit, pasting works. |
| **Error states** | Always **one** sentence (“Anmeldung fehlgeschlagen. Bitte Benutzername, Passwort und Bestätigungscode prüfen.”); an unknown user costs the same time as a wrong password. Lockout per address (IP) as the main protection, lockout per account as an emergency brake with an alarm. |
| **Invitation** | Link: choose a password + set up the authenticator. First account via command line. |
| **Account page** | Role, passkeys (list, add with a code for confirmation), two-factor state. |
| **Session** | New token per sign-in, only the hash stored, absolute and idle duration. |

![Fleet sign-in](../bilder/konzept-mehrfach/fleet-login.png)

**Fleet, step 1** (model for drafts 20 and 22).

| | |
|---|---|
| ![Fleet second step, phone](../bilder/konzept-mehrfach/fleet-login-2fa-handy.png)<br>**Fleet, step 2 on the phone** (model for draft 23). | ![Fleet account, phone](../bilder/konzept-mehrfach/fleet-konto-handy.png)<br>**Fleet, account** (model for draft 28). |

### 9.2 Actual: newsletter

![Newsletter sign-in today](../bilder/konzept-mehrfach/newsletter-anmelden-heute-zugeschnitten.png)

**Newsletter today (excerpt):** one card, “Mit Passkey anmelden”, “Kein Passkey zur Hand?”.

Passkey only (decision of 4.12., card 37B8D811: password sign-in removed, no user name, discoverable
keys); mail link for a new passkey (60 min, one-time, answer always the same); invitation 48 h; several passkeys, the
last one stays; account page; session 12 h. Technology: Rust, Svelte, check in the program (`src/passkey.rs`,
`frontend/src/verwaltung/Anmelden.svelte`, `Einrichten.svelte`, `seiten/Konto.svelte`).

### 9.3 Target: the drafts

**Variant A: passkey only (recommendation, decision 1 “no”).** Fleet frame, one step, no password.

| | |
|---|---|
| ![Draft 20](../bilder/konzept-mehrfach/e20-anmelden-passkey-desktop-hell.png)<br>**Draft 20 · Variant A, desktop.** *Check here:* Fleet frame with logo, slogan, illustration; one primary button “Mit Passkey anmelden”; below it the way without a passkey. The step indicator is dropped because there is only one step. | ![Draft 21](../bilder/konzept-mehrfach/e21-anmelden-passkey-handy-hell.png)<br>**Draft 21 · Variant A, phone.** Only the form, as with Fleet. |

**Variant B: password + authenticator code (decision 1 “yes”).** The way Fleet shows it.

| | |
|---|---|
| ![Draft 22](../bilder/konzept-mehrfach/e22-anmelden-passwort-desktop-hell.png)<br>**Draft 22 · Variant B, step 1, desktop.** User name, password, “Weiter zur Bestätigung”, passkey as an alternative. | ![Draft 23](../bilder/konzept-mehrfach/e23-anmelden-code-handy-hell.png)<br>**Draft 23 · Variant B, step 2, phone.** Six code fields, passkey as an alternative, back. |

**Error and lockout (same for both variants).**

| | |
|---|---|
| ![Draft 24](../bilder/konzept-mehrfach/e24-fehler-handy-hell.png)<br>**Draft 24 · Error.** Always the same one sentence, whatever was wrong (reveals nothing about accounts). The main button stays active. | ![Draft 25](../bilder/konzept-mehrfach/e25-gesperrt-handy-hell.png)<br>**Draft 25 · Lockout.** Only **one** message with a time; the main button is inactive and names the reason; the way for the person stays open (link by e-mail, also valid during the lockout). |

**Invitation and first person.**

| | |
|---|---|
| ![Draft 26](../bilder/konzept-mehrfach/e26-einrichten-handy-hell.png)<br>**Draft 26 · Setup link, phone.** Name and address are already filled in; one button “Passkey einrichten”; the link names its remaining time. | **The first person via `setup.sh`:** `setup.sh` asks (as today) for address, database and **name and address of the first person** and creates them as superadmin. At the end it prints **one setup link** (valid for 60 minutes, one-time). The person opens it on the phone or computer and sees draft 26. There is no password and no initial password in the terminal. If the link expires, the person requests a new one by e-mail on the sign-in page (draft 20, lower button); if no mail is set up yet, `admin.sh anlegen` creates a new link (as today). Further people are invited by the administration (link by mail, 48 hours). With variant B this page additionally gets choosing a password and the authenticator key (QR). |

### 9.4 Comparison and takeover plan

| Building block | Newsletter today | Target (recommendation) | Effort |
|---|---|---|---|
| Two-column page, brand area with logo and illustration, phone layout, light/dark | plain card | **adopt** (drafts 20, 21) | 1.5 days |
| Passkey button, “Kein Passkey zur Hand?” | yes | stays, moves into the new frame | 0.5 |
| Error states: one sentence, lockout per address + account, alarm | same answer for every error, throttling of passkey attempts only partly | **adopt** (drafts 24, 25); mail to administrators on account lockout | 1.5 |
| Account page in Fleet style (profile, passkeys, devices) | account page exists | align the look, add device list (draft 28) | 1 |
| Invitation/setup in Fleet style, first person | exists | align the look (draft 26) | 0.5 |
| Renewed confirmation for sensitive changes | – | **new** (section 9.5, draft 27) | 1 |
| **Password + authenticator code (TOTP)** | removed on 4.12. | **only after Lino's answer (decision 1)**, default: not | +4 to 5 days |
| Passkey alone from known networks | – | dropped (a passkey is enough on its own anyway) | – |

**Adaptations compared to Fleet, reasoned individually.** Everything else stays as with Fleet (structure, spacing, step indicator, button types, footer).

| Fleet | Newsletter | Reason |
|---|---|---|
| Green | blue of the newsletter administration (`#0054a3`, lighter in dark) | The administration is blue; Fleet green would make the page look like another app after signing in. |
| Logo house, “thermoctl FLEET” | logo letter, “newsletter VERWALTUNG” | own product |
| Illustration of residential houses, slogan “Ihre Liegenschaften …” | illustration of letters with a check mark, slogan “Ihre Newsletter. Ein guter Eindruck. Ein klarer Überblick.” | same form, own content |
| Line “Einblicke, die Privatsphäre respektieren” | “Adressen bleiben auf diesem Server” | fits what is worth protecting here |
| Footer “Mit Ruhe verwalten” and “Geschützter Zugang” | “Alles im Blick” and “Geschützter Zugang” | only the slogan differs |
| Step indicator | none with variant A (one step) | an indicator “1 of 1” would be noise |

### 9.5 Renewed confirmation (re-auth) for sensitive changes

![Renewed confirmation](../bilder/konzept-mehrfach/e27-neu-bestaetigen-desktop-hell.png)

**Draft 27 · Confirm again, desktop.** *Check here:* the window names what is being changed and offers **one** button (“Mit Passkey bestätigen”, with variant B additionally authenticator code).

Whoever has a page that could cause damage with a stolen session (open phone) confirms again. The confirmation is valid for
**5 minutes** (also for further such changes), after that the program asks again. Sensitive are: credentials
of a mail server, website key and Turnstile, switches of the assistant, photo sources, proxy network, changing or removing people,
groups and passkeys, export of all subscribers. If the confirmation fails, the change stays
unsaved and the page stays open. Fleet needs the same building block for “Passwort ändern” (DE463E28 part 3).

### 9.6 My account, alignment with Fleet (card DE463E28)

![My account](../bilder/konzept-mehrfach/e28-konto-handy-hell.png)

**Draft 28 · My account, phone.** *Check here:* profile (name, address, group), passkeys (add, remove; the last one stays),
signed-in devices (individually or “Überall außer hier abmelden”).

**State of the alignment:** the card text of DE463E28 could not be read in this session (no access to the board). What was readable was the handover
of the brain of 9.12. (“Teil 3 Mein Konto”): *change password (old password + second factor), new TOTP with QR, name/e-mail, view and sign out
sessions; model Todolino “Konto”; security-relevant, mind re-auth.* Against this text:

| Building block of Fleet “Mein Konto” | Newsletter |
|---|---|
| Change name and e-mail | **yes**; e-mail change only with a confirmation mail to the new address and renewed confirmation |
| View and sign out sessions | **yes** (draft 28, “Angemeldete Geräte”) |
| Manage passkeys | **yes**, already exists |
| Change password (old password + second factor) | **only with variant B** |
| Set up authenticator anew with QR | **only with variant B** |
| Renewed confirmation | shared building block (9.5) |

**Open:** whether Fleet uses the same label for the session list (“Angemeldete Geräte”) and how long the renewed
confirmation is valid there remains for the alignment by the brain **before the start of building**; differing building blocks are built
in Fleet, here only integrated. Fleet is Python, newsletter Rust: **concepts and texts are shared, code is not.**

## 10. Effort and build order

Estimated in working days of one agent with tests (Rust, Svelte, E2E, pictures light/dark, update probe).

| Stage | Content | Days |
|---|---|---|
| **0** | Accept and merge PR #25 (stage 2) (prerequisite, not part of this effort) | – |
| **A** | Login look, error states, account, renewed confirmation (section 9, without password/TOTP) | 5.5 |
| **B** | Data model: `newsletters`, `abos`, migration `0021`, mirror, takeover, checks, update probe | 5 |
| **C** | Public routes: selection page, `/anmelden/<kennung>`, confirmation/unsubscribe per subscription, website route + PHP | 4 |
| **D** | Administration: page Newsletter, switcher, texts/mails/sender/logo/website per newsletter, recipient subscriptions, import/export, sending | 7 |
| **E** | Rights per newsletter (`gruppe_newsletter`, central check, matrix test), MCP parameter. **Built on 11.12.2026** (`src/rechte.rs`, `tests/rechte.rs`) | 3 |
| **F** | Shrink `.env`: registry, `settings.sh`, `setup.sh`, detect proxy network, switches of the installation, withdrawal of fallbacks, docs | 3 |
| **Total** | | **27.5** (with password + TOTP **32**) |

**Order, not in parallel in the same branch, one branch per stage, each into `main` after green CI and acceptance:**
0 → B → E (rights need the model before the UI lets you create newsletters) → C → D → F → A. Reason: B and E
are invisible and dangerous if built later; D only once model and rights are in place. A is independent and can
go in between at any time, but never in the same branch (tests/pictures interfere), F last because it requires the takeovers from B/D.

## 11. Open decisions for Lino (recommendation first)

At most five. On card 6F928B30 and on the level of logo/colour/key there is **no deviation from the cards**, so no question.

1. **Bring back password and authenticator code?** **Recommendation: no** (drafts 20/21). Adopt look and flow of Fleet,
   passkey stays the only way. The alternative looks like drafts 22/23. *Contradiction:* on 4.12. Lino decided
   “passkey only”, now they like the Fleet login (which knows password + code). With “yes” come 4 to 5 days and guessable accesses again.
2. **Terms:** **Recommendation:** in the UI the list is called **“Newsletter”**, the single issue **“Versand”**
   (already so in the menu). Alternatively “Liste” like Listmonk. To be settled right away, because texts and mails name it.
3. **Confirmation per newsletter?** **Recommendation: yes,** every signup gets its own confirmation mail, also for a
   known address (clean consent per purpose, no “reveals whether known”). Alternative: activate an already confirmed
   address immediately for further newsletters (more convenient, legally thinner).
4. **Unsubscribe:** **Recommendation:** the link unsubscribes **only this newsletter**, the page then offers “unsubscribe
   from all” (draft 15). Alternative: the link always unsubscribes from all.
5. **Way back after the second newsletter:** **Recommendation:** the simple way back applies only until the second newsletter
   (warning on creation, draft 5), after that only via the backup. Alternative: mirror permanently (costs about 2 days more and
   keeps the old columns longer).

**Lino's answers (10.12.2026, 06:44–06:46, card 5E69F4C5):** all five as recommended. 1: no, passkey stays the
only way (Fleet look yes, password and code no). 2: “Newsletter” for the list, “Versand” for the issue.
3: confirmation per newsletter, also for a known address. 4: the link unsubscribes only this newsletter, the page offers
“unsubscribe from all”. 5: simple way back only until the second newsletter, after that only via the backup. On 10.12.
(08:20) Lino accepted the concept. Stage B builds on it (section 3).

Not asked but settled (follows the cards or can be reverted): archive instead of delete; the sender address stays on the mail server;
template builder later; groups “all newsletters” as default; **logo, accent colour, website key and Turnstile per newsletter, with a default from the customer**
(as card 5E69F4C5); **`.env` only with the 8 start entries**, section 8 (as card 6F928B30); the public assistant access is switched in the administration
(as the card says, with renewed confirmation); the login adopts the Fleet look in blue.

## 12. Risks

- **Stage 2 has been in `main` since 10.12.:** migration `0021` builds on it (done).
- **Leaks between newsletters:** every new query without a filter would be a data leak; hence central check and
  matrix test (section 5).
- **The term “newsletter” in code and assistant** today means the issue (`newsletter_liste`, `newsletter campaign`);
  renaming only in the UI, names in code and tools stay for backwards compatibility.
- **Migration on a running installation:** hence check numbers in the migration job, backup, update probe.
